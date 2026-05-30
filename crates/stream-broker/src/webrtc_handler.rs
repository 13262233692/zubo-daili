//! WebRTC 处理器 - 点对点连接管理

use std::sync::Arc;
use tokio::sync::Mutex;
use flume;
use tracing::*;
use anyhow::{anyhow, Result};
use serde::{Serialize, Deserialize};
use bytes::Bytes;

use webrtc::api::APIBuilder;
use webrtc::peer_connection::configuration::RTCConfiguration;
use webrtc::peer_connection::RTCPeerConnection;
use webrtc::peer_connection::sdp::session_description::RTCSessionDescription;
use webrtc::data_channel::RTCDataChannel;
use webrtc::ice_transport::ice_server::RTCIceServer;
use webrtc::ice_transport::ice_candidate::RTCIceCandidateInit;

use ply_parser::PointCloudFrame;
use crate::peer::PeerRole;
use crate::config::StreamQuality;
use crate::encoded_frame::EncodedFrame;

/// WebRTC 事件
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WebRtcEvent {
    /// 连接状态变化
    ConnectionStateChange(String),
    /// ICE 候选可用
    IceCandidate {
        candidate: String,
        sdp_mid: Option<String>,
        sdp_mline_index: Option<u16>,
    },
    /// 数据通道消息
    DataChannelMessage(String),
    /// 统计更新
    StatsUpdate {
        bitrate: f64,
        rtt: f64,
        jitter: f64,
    },
    /// 错误
    Error(String),
}

/// WebRTC 处理器
pub struct WebRtcHandler {
    peer_connection: Arc<RTCPeerConnection>,
    data_channel: Arc<Mutex<Option<Arc<RTCDataChannel>>>>,
    event_sender: flume::Sender<WebRtcEvent>,
    event_receiver: flume::Receiver<WebRtcEvent>,
    quality: Mutex<StreamQuality>,
    role: PeerRole,
    connected: Mutex<bool>,
}

impl WebRtcHandler {
    /// 创建新的 WebRTC 处理器
    pub async fn new(role: PeerRole) -> Result<Self> {
        let (event_sender, event_receiver) = flume::unbounded();

        let config = RTCConfiguration {
            ice_servers: vec![
                RTCIceServer {
                    urls: vec![
                        "stun:stun.l.google.com:19302".to_string(),
                        "stun:stun1.l.google.com:19302".to_string(),
                    ],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let api = APIBuilder::new().build();
        let peer_connection = Arc::new(api.new_peer_connection(config).await?);

        let handler = Self {
            peer_connection: peer_connection.clone(),
            data_channel: Arc::new(Mutex::new(None)),
            event_sender: event_sender.clone(),
            event_receiver,
            quality: Mutex::new(StreamQuality::High),
            role,
            connected: Mutex::new(false),
        };

        handler.setup_event_handlers(peer_connection.clone(), event_sender.clone()).await;

        Ok(handler)
    }

    /// 设置事件处理器
    async fn setup_event_handlers(
        &self,
        pc: Arc<RTCPeerConnection>,
        event_sender: flume::Sender<WebRtcEvent>,
    ) {
        let event_sender_clone = event_sender.clone();
        pc.on_ice_candidate(Box::new(move |candidate| {
            let event_sender = event_sender_clone.clone();
            Box::pin(async move {
                if let Some(c) = candidate {
                    let json = match c.to_json() {
                        Ok(j) => j,
                        Err(e) => {
                            warn!("Failed to serialize ICE candidate: {}", e);
                            return;
                        }
                    };
                    
                    let event = WebRtcEvent::IceCandidate {
                        candidate: json.candidate,
                        sdp_mid: json.sdp_mid,
                        sdp_mline_index: json.sdp_mline_index,
                    };
                    let _ = event_sender.send(event);
                }
            })
        }));

        let event_sender_clone = event_sender.clone();
        pc.on_peer_connection_state_change(Box::new(move |state| {
            let event_sender = event_sender_clone.clone();
            Box::pin(async move {
                info!("Peer connection state changed: {:?}", state);
                let _ = event_sender.send(WebRtcEvent::ConnectionStateChange(format!("{:?}", state)));
            })
        }));

        let event_sender_clone = event_sender.clone();
        let data_channel_clone = self.data_channel.clone();
        pc.on_data_channel(Box::new(move |dc| {
            let event_sender = event_sender_clone.clone();
            let data_channel = data_channel_clone.clone();
            Box::pin(async move {
                info!("Data channel created: {}", dc.label());
                
                *data_channel.lock().await = Some(dc.clone());
                
                let event_sender_clone = event_sender.clone();
                dc.on_message(Box::new(move |msg| {
                    let event_sender = event_sender_clone.clone();
                    Box::pin(async move {
                        if let Ok(text) = String::from_utf8(msg.data.to_vec()) {
                            let _ = event_sender.send(WebRtcEvent::DataChannelMessage(text));
                        }
                    })
                }));
            })
        }));

        if self.role == PeerRole::Expert {
            let event_sender_clone = event_sender.clone();
            let data_channel_clone = self.data_channel.clone();
            match pc.create_data_channel("surgixr-pointcloud", None).await {
                Ok(dc) => {
                    info!("Created point cloud data channel");
                    
                    *data_channel_clone.lock().await = Some(dc.clone());
                    
                    let event_sender_clone2 = event_sender_clone.clone();
                    dc.on_open(Box::new(move || {
                        info!("Data channel opened");
                        Box::pin(async move {})
                    }));
                    
                    dc.on_message(Box::new(move |msg| {
                        let event_sender = event_sender_clone2.clone();
                        Box::pin(async move {
                            if let Ok(text) = String::from_utf8(msg.data.to_vec()) {
                                let _ = event_sender.send(WebRtcEvent::DataChannelMessage(text));
                            }
                        })
                    }));
                }
                Err(e) => {
                    warn!("Failed to create data channel: {}", e);
                }
            }
        }
    }

    /// 创建 SDP Offer
    pub async fn create_offer(&self) -> Result<(String, String)> {
        let offer = self.peer_connection.create_offer(None).await?;
        self.peer_connection.set_local_description(offer.clone()).await?;
        
        Ok((offer.sdp, offer.sdp_type.to_string()))
    }

    /// 设置远程 Offer
    pub async fn set_remote_offer(&self, sdp: &str, sdp_type: &str) -> Result<()> {
        let desc = match sdp_type {
            "offer" => RTCSessionDescription::offer(sdp.to_string())?,
            "answer" => RTCSessionDescription::answer(sdp.to_string())?,
            "pranswer" => RTCSessionDescription::pranswer(sdp.to_string())?,
            _ => return Err(anyhow!("Unsupported SDP type: {}", sdp_type)),
        };
        self.peer_connection.set_remote_description(desc).await?;
        Ok(())
    }

    /// 创建 SDP Answer
    pub async fn create_answer(&self) -> Result<(String, String)> {
        let answer = self.peer_connection.create_answer(None).await?;
        self.peer_connection.set_local_description(answer.clone()).await?;
        
        Ok((answer.sdp, answer.sdp_type.to_string()))
    }

    /// 设置远程 Answer
    pub async fn set_remote_answer(&self, sdp: &str, sdp_type: &str) -> Result<()> {
        let desc = match sdp_type {
            "offer" => RTCSessionDescription::offer(sdp.to_string())?,
            "answer" => RTCSessionDescription::answer(sdp.to_string())?,
            "pranswer" => RTCSessionDescription::pranswer(sdp.to_string())?,
            _ => return Err(anyhow!("Unsupported SDP type: {}", sdp_type)),
        };
        self.peer_connection.set_remote_description(desc).await?;
        *self.connected.lock().await = true;
        Ok(())
    }

    /// 添加 ICE 候选
    pub async fn add_ice_candidate(
        &self,
        candidate: &str,
        sdp_mid: Option<&str>,
        sdp_mline_index: Option<u16>,
    ) -> Result<()> {
        
        let init = RTCIceCandidateInit {
            candidate: candidate.to_string(),
            sdp_mid: sdp_mid.map(|s| s.to_string()),
            sdp_mline_index,
            username_fragment: None,
        };
        
        self.peer_connection.add_ice_candidate(init).await?;
        Ok(())
    }

    /// 发送点云帧
    pub async fn send_frame(&self, frame: PointCloudFrame) -> Result<()> {
        if !*self.connected.lock().await {
            return Ok(());
        }

        let frame_data = frame.to_bytes();
        let compressed = match ply_parser::compression::compress_frame_with_stats(&frame_data) {
            Ok((data, stats)) => {
                trace!(
                    "Frame compressed: {} -> {} bytes (ratio: {:.2}x)",
                    stats.original_size,
                    stats.compressed_size,
                    stats.ratio
                );
                data
            }
            Err(e) => {
                warn!("Frame compression failed: {}", e);
                frame_data
            }
        };

        let mut message = Vec::with_capacity(compressed.len() + 8);
        message.extend_from_slice(&0x53555247u32.to_le_bytes());
        message.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        message.extend_from_slice(&compressed);

        let dc_guard = self.data_channel.lock().await;
        if let Some(dc) = &*dc_guard {
            dc.send(&message.into()).await?;
        }

        Ok(())
    }

    /// 发送预编码的帧（零拷贝）
    pub async fn send_encoded_frame(&self, encoded: &EncodedFrame) -> Result<()> {
        if !*self.connected.lock().await {
            return Ok(());
        }

        let dc_guard = self.data_channel.lock().await;
        if let Some(dc) = &*dc_guard {
            dc.send(&encoded.data).await?;
        }

        Ok(())
    }

    /// 发送控制消息
    pub async fn send_control_message(&self, message: &str) -> Result<()> {
        let dc_guard = self.data_channel.lock().await;
        if let Some(dc) = &*dc_guard {
            dc.send(&Bytes::copy_from_slice(message.as_bytes())).await?;
        }
        Ok(())
    }

    /// 更新流质量
    pub async fn set_quality(&self, quality: StreamQuality) {
        *self.quality.lock().await = quality;
    }

    /// 获取当前流质量
    pub async fn quality(&self) -> StreamQuality {
        *self.quality.lock().await
    }

    /// 获取连接状态
    pub async fn is_connected(&self) -> bool {
        *self.connected.lock().await
    }

    /// 获取对等连接引用
    pub fn peer_connection(&self) -> &Arc<RTCPeerConnection> {
        &self.peer_connection
    }

    /// 接收事件
    pub async fn recv_event(&self) -> Result<WebRtcEvent, flume::RecvError> {
        self.event_receiver.recv_async().await
    }

    /// 关闭连接
    pub async fn close(&self) -> Result<()> {
        info!("Closing WebRTC connection");
        *self.connected.lock().await = false;
        self.peer_connection.close().await?;
        Ok(())
    }
}

impl Drop for WebRtcHandler {
    fn drop(&mut self) {
        let pc = self.peer_connection.clone();
        tokio::spawn(async move {
            let _ = pc.close().await;
        });
    }
}
