//! StreamBroker - 手术点云流分发服务
//!
//! 负责接收深度相机阵列的组播点云流，通过 WebRTC 分发给远程专家。

pub mod config;
pub mod frame_buffer;
pub mod multicast;
pub mod session;
pub mod peer;
pub mod signaling;
pub mod webrtc_handler;
pub mod metrics;
pub mod types;
pub mod encoded_frame;
pub mod annotation;

pub use config::*;
pub use frame_buffer::*;
pub use multicast::*;
pub use session::*;
pub use peer::*;
pub use signaling::*;
pub use webrtc_handler::*;
pub use metrics::*;
pub use types::*;
pub use encoded_frame::*;

use std::collections::HashMap;
use std::sync::Arc;
use parking_lot::RwLock;
use tokio::sync::broadcast;
use flume;
use tracing::*;
use uuid::Uuid;

/// StreamBroker 主服务
#[derive(Clone)]
pub struct StreamBroker {
    config: BrokerConfig,
    sessions: Arc<RwLock<HashMap<SessionId, Arc<Session>>>>,
    peers: Arc<RwLock<HashMap<PeerId, Arc<Peer>>>>,
    metrics: Arc<MetricsCollector>,
    frame_encoder: Arc<FrameEncoder>,
    encode_pool: Arc<rayon::ThreadPool>,
    frame_sender: flume::Sender<(SessionId, Arc<PointCloudFrame>)>,
    frame_receiver: flume::Receiver<(SessionId, Arc<PointCloudFrame>)>,
    shutdown: broadcast::Sender<()>,
}

impl StreamBroker {
    /// 创建新的 StreamBroker 实例
    pub fn new(config: BrokerConfig) -> Self {
        let (shutdown, _) = broadcast::channel(16);
        let (frame_sender, frame_receiver) = flume::unbounded();
        
        let encode_pool = rayon::ThreadPoolBuilder::new()
            .num_threads(std::cmp::max(2, num_cpus::get() / 2))
            .thread_name(|i| format!("encode-{}", i))
            .build()
            .expect("Failed to create encode thread pool");

        let broker = Self {
            config,
            sessions: Arc::new(RwLock::new(HashMap::new())),
            peers: Arc::new(RwLock::new(HashMap::new())),
            metrics: Arc::new(MetricsCollector::new()),
            frame_encoder: Arc::new(FrameEncoder::new(60)),
            encode_pool: Arc::new(encode_pool),
            frame_sender,
            frame_receiver,
            shutdown,
        };

        broker
    }

    /// 启动所有服务
    pub async fn start(&self) -> anyhow::Result<()> {
        info!("Starting StreamBroker...");
        
        self.create_default_session().await?;
        
        let multicast_rx = MulticastReceiver::new(
            self.config.multicast_addr,
            self.config.interface_addr.clone(),
        )?;
        
        let broker_clone = self.clone();
        tokio::spawn(async move {
            if let Err(e) = multicast_rx.run(broker_clone.frame_sender.clone()).await {
                error!("Multicast receiver error: {}", e);
            }
        });

        let broker_clone = self.clone();
        tokio::spawn(async move {
            broker_clone.process_frames().await;
        });

        let signaling_server = SignalingServer::new(
            self.clone(),
            self.config.signaling_addr,
        );
        
        tokio::spawn(async move {
            if let Err(e) = signaling_server.run().await {
                error!("Signaling server error: {}", e);
            }
        });

        if self.config.metrics_enabled {
            let metrics_exporter = MetricsExporter::new(
                self.metrics.clone(),
                self.config.metrics_addr,
            );
            tokio::spawn(async move {
                if let Err(e) = metrics_exporter.run().await {
                    error!("Metrics exporter error: {}", e);
                }
            });
        }

        info!("StreamBroker started successfully");
        Ok(())
    }

    /// 处理接收到的帧
    async fn process_frames(self) {
        let frame_receiver = self.frame_receiver.clone();
        let mut shutdown_rx = self.shutdown.subscribe();
        
        loop {
            tokio::select! {
                Ok((session_id, frame)) = frame_receiver.recv_async() => {
                    self.handle_frame(session_id, frame).await;
                }
                _ = shutdown_rx.recv() => {
                    break;
                }
            }
        }
    }

    /// 处理单帧数据
    async fn handle_frame(&self, session_id: SessionId, frame: Arc<PointCloudFrame>) {
        let frame_size = frame.uncompressed_size();
        let point_count = frame.point_count();
        
        self.metrics.record_frame_received(frame_size, point_count);

        if let Some(session) = self.get_session(&session_id) {
            session.buffer_frame(frame.clone()).await;
            self.metrics.record_frame_buffered(point_count);
            
            let session_clone = session.clone();
            let encoder_clone = self.frame_encoder.clone();
            let pool_clone = self.encode_pool.clone();
            let metrics_clone = self.metrics.clone();
            
            tokio::task::spawn_blocking(move || {
                let peer_count = session_clone.peer_count();
                if peer_count == 0 {
                    return;
                }
                
                let qualities_needed = session_clone.get_required_qualities();
                if qualities_needed.is_empty() {
                    return;
                }
                
                let merged_frame = session_clone.annotation_manager().merge_into_frame(&frame);
                let frame_to_encode = Arc::new(merged_frame);
                
                let encode_start = std::time::Instant::now();
                let mut encoded_frames = std::collections::HashMap::new();
                
                for quality in qualities_needed {
                    let encoded = pool_clone.install(|| {
                        encoder_clone.encode(&frame_to_encode, quality)
                    });
                    encoded_frames.insert(quality, encoded);
                }
                
                let encode_time = encode_start.elapsed();
                trace!(
                    "Frame #{} encoded in {:?} for {} qualities",
                    frame.frame_number,
                    encode_time,
                    encoded_frames.len()
                );
                
                let peer_ids = session_clone.get_peer_ids();
                let mut sent_count = 0;
                
                for (peer_id, quality) in peer_ids {
                    if let Some(encoded) = encoded_frames.get(&quality) {
                        if let Some(peer) = session_clone.get_peer(&peer_id) {
                            match peer.try_send_encoded_frame(encoded.clone()) {
                                Ok(_) => {
                                    sent_count += 1;
                                    metrics_clone.record_frame_sent(encoded.compressed_size, &peer_id.to_string());
                                }
                                Err(e) => {
                                    warn!("Failed to queue frame for peer {}: {}", peer_id, e);
                                }
                            }
                        }
                    }
                }
                
                if sent_count > 0 {
                    trace!(
                        "Frame #{} distributed to {} peers (encoded in {:?})",
                        frame.frame_number,
                        sent_count,
                        encode_time
                    );
                }
            });
        } else {
            warn!("Received frame for unknown session: {}", session_id);
        }
    }

    /// 创建默认会话
    async fn create_default_session(&self) -> anyhow::Result<()> {
        let session_id = SessionId::from(Uuid::new_v4());
        let session = Session::new(
            session_id.clone(),
            "default-surgery".to_string(),
            self.config.frame_buffer_capacity,
        );
        
        self.sessions.write().insert(session_id, Arc::new(session));
        Ok(())
    }

    /// 获取会话
    pub fn get_session(&self, id: &SessionId) -> Option<Arc<Session>> {
        self.sessions.read().get(id).cloned()
    }

    /// 获取所有会话
    pub fn get_all_sessions(&self) -> Vec<Arc<Session>> {
        self.sessions.read().values().cloned().collect()
    }

    /// 添加对等连接
    pub fn add_peer(&self, peer: Peer) -> PeerId {
        let peer_id = peer.id().clone();
        self.peers.write().insert(peer_id.clone(), Arc::new(peer));
        self.metrics.peer_connected();
        peer_id
    }

    /// 移除对等连接
    pub fn remove_peer(&self, id: &PeerId) {
        if self.peers.write().remove(id).is_some() {
            self.metrics.peer_disconnected();
        }
    }

    /// 获取对等连接
    pub fn get_peer(&self, id: &PeerId) -> Option<Arc<Peer>> {
        self.peers.read().get(id).cloned()
    }

    /// 获取指标收集器
    pub fn metrics(&self) -> &MetricsCollector {
        &self.metrics
    }

    /// 获取配置
    pub fn config(&self) -> &BrokerConfig {
        &self.config
    }

    /// 优雅关闭
    pub fn shutdown(&self) {
        info!("Shutting down StreamBroker...");
        let _ = self.shutdown.send(());
    }
}

/// 点云帧类型（从 ply-parser 导入）
pub use ply_parser::PointCloudFrame;
pub use ply_parser::PointXYZRGB;
