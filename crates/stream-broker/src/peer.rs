//! 对等连接管理 - 管理 WebRTC 对等方

use std::sync::Arc;
use parking_lot::RwLock;
use tokio::sync::Mutex;
use flume;
use tracing::*;
use anyhow::Result;
use uuid::Uuid;
use serde::{Deserialize, Serialize};

use ply_parser::PointCloudFrame;
use crate::config::{PeerConfig, StreamQuality};
use crate::webrtc_handler::{WebRtcHandler, WebRtcEvent};
use crate::encoded_frame::EncodedFrame;

/// 对等方角色
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeerRole {
    /// 专家 - 完全访问权限
    Expert,
    /// 观摩者 - 仅观看权限
    Viewer,
}

impl std::fmt::Display for PeerRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PeerRole::Expert => write!(f, "expert"),
            PeerRole::Viewer => write!(f, "viewer"),
        }
    }
}

impl std::str::FromStr for PeerRole {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "expert" => Ok(PeerRole::Expert),
            "viewer" => Ok(PeerRole::Viewer),
            _ => Err(format!("Unknown role: {}", s)),
        }
    }
}

/// 对等方统计信息
#[derive(Debug, Clone, Serialize)]
pub struct PeerStats {
    pub peer_id: String,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub frames_sent: u64,
    pub current_bitrate: f64,
    pub round_trip_time: f64,
    pub jitter: f64,
    pub packets_lost: u64,
}

/// 对等连接
#[derive(Clone)]
pub struct Peer {
    id: PeerId,
    role: PeerRole,
    display_name: String,
    config: Arc<RwLock<PeerConfig>>,
    webrtc: Arc<Mutex<Option<Arc<WebRtcHandler>>>>,
    encoded_frame_sender: flume::Sender<Arc<EncodedFrame>>,
    event_receiver: flume::Receiver<WebRtcEvent>,
    stats: Arc<RwLock<PeerStats>>,
    joined_at: f64,
    connected: Arc<RwLock<bool>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PeerId(pub String);

impl From<Uuid> for PeerId {
    fn from(uuid: Uuid) -> Self {
        PeerId(uuid.to_string())
    }
}

impl std::fmt::Display for PeerId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl Peer {
    /// 创建新的对等方
    pub fn new(
        role: PeerRole,
        display_name: String,
        config: PeerConfig,
    ) -> Self {
        let (encoded_frame_sender, encoded_frame_receiver) = flume::bounded::<Arc<EncodedFrame>>(64);
        let (_event_sender, event_receiver) = flume::unbounded::<WebRtcEvent>();

        let peer_id = PeerId::from(Uuid::new_v4());

        let peer = Self {
            id: peer_id.clone(),
            role,
            display_name,
            config: Arc::new(RwLock::new(config)),
            webrtc: Arc::new(Mutex::new(None)),
            encoded_frame_sender,
            event_receiver,
            stats: Arc::new(RwLock::new(PeerStats {
                peer_id: peer_id.0,
                bytes_sent: 0,
                bytes_received: 0,
                frames_sent: 0,
                current_bitrate: 0.0,
                round_trip_time: 0.0,
                jitter: 0.0,
                packets_lost: 0,
            })),
            joined_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs_f64(),
            connected: Arc::new(RwLock::new(false)),
        };

        let peer_clone = peer.clone();
        tokio::spawn(async move {
            peer_clone.run_send_loop(encoded_frame_receiver).await;
        });

        peer
    }

    /// 发送循环 - 从队列消费编码帧并发送给 WebRTC
    async fn run_send_loop(
        &self,
        receiver: flume::Receiver<Arc<EncodedFrame>>,
    ) {
        trace!("Peer {} send loop started", self.id);
        
        while let Ok(encoded) = receiver.recv_async().await {
            if !*self.connected.read() {
                continue;
            }
            
            let webrtc_opt = self.webrtc.lock().await.clone();
            if let Some(webrtc) = webrtc_opt {
                match webrtc.send_encoded_frame(&encoded).await {
                    Ok(_) => {
                        let mut stats = self.stats.write();
                        stats.bytes_sent += encoded.compressed_size as u64;
                        stats.frames_sent += 1;
                    }
                    Err(e) => {
                        warn!(
                            "Failed to send encoded frame #{} to peer {}: {}",
                            encoded.frame_number,
                            self.id,
                            e
                        );
                    }
                }
            }
        }
        
        trace!("Peer {} send loop exited", self.id);
    }

    /// 设置 WebRTC 处理器
    pub async fn set_webrtc_handler(&self, handler: WebRtcHandler) {
        *self.webrtc.lock().await = Some(Arc::new(handler));
        *self.connected.write() = true;
    }

    /// 尝试非阻塞地发送编码帧（背压机制）
    pub fn try_send_encoded_frame(&self, encoded: Arc<EncodedFrame>) -> Result<(), flume::TrySendError<Arc<EncodedFrame>>> {
        if !*self.connected.read() {
            return Err(flume::TrySendError::Disconnected(encoded));
        }
        
        match self.encoded_frame_sender.try_send(encoded) {
            Ok(_) => Ok(()),
            Err(flume::TrySendError::Full(dropped)) => {
                warn!(
                    "Peer {} frame queue full, dropping frame #{}",
                    self.id,
                    dropped.frame_number
                );
                Err(flume::TrySendError::Full(dropped))
            }
            Err(e) => Err(e),
        }
    }

    /// 发送帧给对等方（旧方法，保留用于兼容）
    pub async fn send_frame(&self, frame: PointCloudFrame) -> Result<()> {
        if !*self.connected.read() {
            return Ok(());
        }

        let config = self.config.read().clone();
        let processed_frame = self.process_frame(frame, &config.quality);

        let frame_size = processed_frame.uncompressed_size() as u64;
        
        if let Some(webrtc) = self.webrtc.lock().await.clone() {
            webrtc.send_frame(processed_frame).await?;
            
            let mut stats = self.stats.write();
            stats.bytes_sent += frame_size;
            stats.frames_sent += 1;
        }

        Ok(())
    }

    /// 根据质量设置处理帧
    fn process_frame(&self, frame: PointCloudFrame, quality: &StreamQuality) -> PointCloudFrame {
        let factor = quality.downsample_factor();
        if factor > 1 {
            frame.downsample(factor)
        } else {
            frame
        }
    }

    /// 更新配置
    pub fn update_config(&self, config: PeerConfig) {
        info!(
            "Peer {} config updated: quality={:?}",
            self.id,
            config.quality
        );
        *self.config.write() = config;
    }

    /// 获取配置
    pub fn config(&self) -> PeerConfig {
        self.config.read().clone()
    }

    /// 获取对等方 ID
    pub fn id(&self) -> &PeerId {
        &self.id
    }

    /// 获取角色
    pub fn role(&self) -> PeerRole {
        self.role
    }

    /// 获取显示名称
    pub fn display_name(&self) -> &str {
        &self.display_name
    }

    /// 获取统计信息
    pub fn stats(&self) -> PeerStats {
        self.stats.read().clone()
    }

    /// 是否已连接
    pub fn is_connected(&self) -> bool {
        *self.connected.read()
    }

    /// 获取加入时间
    pub fn joined_at(&self) -> f64 {
        self.joined_at
    }

    /// 断开连接
    pub fn disconnect(&self) {
        info!("Peer {} disconnected", self.id);
        *self.connected.write() = false;
    }

    /// 接收 WebRTC 事件
    pub async fn recv_event(&self) -> Result<WebRtcEvent, flume::RecvError> {
        self.event_receiver.recv_async().await
    }

    /// 获取 WebRTC 处理器引用
    pub fn webrtc(&self) -> &Arc<Mutex<Option<Arc<WebRtcHandler>>>> {
        &self.webrtc
    }
}

/// 对等方信息（用于 API 响应）
#[derive(Debug, Clone, Serialize)]
pub struct PeerInfo {
    pub id: String,
    pub role: PeerRole,
    pub display_name: String,
    pub connected: bool,
    pub joined_at: f64,
    pub stats: PeerStats,
}

impl From<&Peer> for PeerInfo {
    fn from(peer: &Peer) -> Self {
        Self {
            id: peer.id.0.clone(),
            role: peer.role,
            display_name: peer.display_name.clone(),
            connected: peer.is_connected(),
            joined_at: peer.joined_at,
            stats: peer.stats(),
        }
    }
}
