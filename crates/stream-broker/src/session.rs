//! 会话管理 - 管理手术会话和帧分发

use std::collections::HashMap;
use std::sync::Arc;
use parking_lot::RwLock;
use tokio::sync::broadcast;
use flume;
use tracing::*;
use anyhow::Result;
use uuid::Uuid;

use ply_parser::PointCloudFrame;
use crate::frame_buffer::FrameBuffer;
use crate::peer::{Peer, PeerId};
use crate::config::StreamQuality;
use crate::types::{SessionId, SessionInfo, SessionStatus};
use crate::encoded_frame::EncodedFrame;
use crate::annotation::{AnnotationManager, AnnotationStroke, AnnotationPoint};

/// 手术会话
pub struct Session {
    id: SessionId,
    title: String,
    frame_buffer: FrameBuffer,
    peers: RwLock<HashMap<PeerId, Arc<Peer>>>,
    encoded_frame_sender: flume::Sender<Arc<EncodedFrame>>,
    command_sender: flume::Sender<SessionCommand>,
    status: RwLock<SessionStatus>,
    annotation_manager: AnnotationManager,
    created_at: f64,
}

#[derive(Debug)]
enum SessionCommand {
    DistributeFrame,
    Shutdown,
}

impl Session {
    /// 创建新会话
    pub fn new(id: SessionId, title: String, buffer_capacity: usize) -> Self {
        let (encoded_frame_sender, _encoded_frame_receiver) = flume::bounded::<Arc<EncodedFrame>>(256);
        let (command_sender, _command_receiver) = flume::unbounded();
        
        let session = Self {
            id: id.clone(),
            title: title.clone(),
            frame_buffer: FrameBuffer::new(buffer_capacity),
            peers: RwLock::new(HashMap::new()),
            encoded_frame_sender,
            command_sender,
            status: RwLock::new(SessionStatus::Waiting),
            annotation_manager: AnnotationManager::new(),
            created_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs_f64(),
        };

        session
    }

    /// 缓冲新帧
    pub async fn buffer_frame(&self, frame: Arc<PointCloudFrame>) {
        trace!(
            "Session {} buffering frame #{} with {} points",
            self.id,
            frame.frame_number,
            frame.point_count()
        );
        
        self.frame_buffer.push((*frame).clone());
        
        if *self.status.read() == SessionStatus::Waiting {
            *self.status.write() = SessionStatus::Live;
        }
    }

    /// 分发最新帧给所有连接的对等方
    /// 注意：此方法已废弃，新的分发逻辑在 StreamBroker::handle_frame 中
    pub async fn distribute_frame(&self) -> Result<()> {
        Ok(())
    }

    /// 获取当前会话需要的所有质量等级
    pub fn get_required_qualities(&self) -> Vec<StreamQuality> {
        let peers = self.peers.read();
        let mut qualities: std::collections::HashSet<_> = peers
            .values()
            .map(|p| p.config().quality)
            .collect();
        qualities.into_iter().collect()
    }

    /// 获取所有 peer 的 ID 和对应的质量等级
    pub fn get_peer_ids(&self) -> Vec<(PeerId, StreamQuality)> {
        self.peers
            .read()
            .iter()
            .map(|(id, peer)| (id.clone(), peer.config().quality))
            .collect()
    }

    /// 根据 ID 获取 peer
    pub fn get_peer(&self, id: &PeerId) -> Option<Arc<Peer>> {
        self.peers.read().get(id).cloned()
    }

    /// 添加对等方
    pub fn add_peer(&self, peer: Arc<Peer>) {
        let peer_id = peer.id().clone();
        info!(
            "Peer {} ({}) joined session {}",
            peer_id,
            peer.display_name(),
            self.id
        );
        
        let mut peers = self.peers.write();
        peers.insert(peer_id, peer);
        
        *self.status.write() = SessionStatus::Live;
    }

    /// 移除对等方
    pub fn remove_peer(&self, peer_id: &PeerId) {
        if self.peers.write().remove(peer_id).is_some() {
            info!("Peer {} left session {}", peer_id, self.id);
        }
        
        if self.peers.read().is_empty() {
            *self.status.write() = SessionStatus::Waiting;
        }
    }

    /// 获取对等方数量
    pub fn peer_count(&self) -> usize {
        self.peers.read().len()
    }

    /// 获取所有对等方
    pub fn get_peers(&self) -> Vec<Arc<Peer>> {
        self.peers.read().values().cloned().collect()
    }

    /// 获取会话信息
    pub fn info(&self) -> SessionInfo {
        SessionInfo {
            id: self.id.0.clone(),
            title: self.title.clone(),
            status: *self.status.read(),
            peer_count: self.peer_count(),
            current_fps: self.frame_buffer.current_fps(),
            latest_frame_number: self.frame_buffer.latest_frame_number(),
            buffer_size: self.frame_buffer.len(),
            created_at: self.created_at,
        }
    }

    /// 订阅编码帧广播
    pub fn encoded_frame_sender(&self) -> &flume::Sender<Arc<EncodedFrame>> {
        &self.encoded_frame_sender
    }

    /// 获取帧缓冲区引用
    pub fn frame_buffer(&self) -> &FrameBuffer {
        &self.frame_buffer
    }

    /// 获取会话 ID
    pub fn id(&self) -> &SessionId {
        &self.id
    }

    /// 获取会话标题
    pub fn title(&self) -> &str {
        &self.title
    }

    /// 获取会话状态
    pub fn status(&self) -> SessionStatus {
        *self.status.read()
    }

    /// 获取标注管理器
    pub fn annotation_manager(&self) -> &AnnotationManager {
        &self.annotation_manager
    }

    /// 开始新的标注画线
    pub fn start_annotation(
        &self,
        peer_id: &PeerId,
        display_name: String,
        color: (u8, u8, u8),
        start_point: AnnotationPoint,
    ) -> String {
        self.annotation_manager.start_stroke(peer_id, display_name, color, start_point)
    }

    /// 添加标注点
    pub fn add_annotation_point(&self, stroke_id: &str, point: AnnotationPoint) -> bool {
        self.annotation_manager.add_to_stroke(stroke_id, point)
    }

    /// 完成标注画线
    pub fn complete_annotation(&self, stroke_id: &str) -> Option<AnnotationStroke> {
        self.annotation_manager.complete_stroke(stroke_id)
    }

    /// 取消标注画线
    pub fn cancel_annotation(&self, stroke_id: &str) {
        self.annotation_manager.cancel_stroke(stroke_id);
    }

    /// 获取所有标注
    pub fn get_annotations(&self) -> Vec<AnnotationStroke> {
        self.annotation_manager.get_all_strokes()
    }

    /// 清除所有标注
    pub fn clear_annotations(&self) {
        self.annotation_manager.clear_all();
    }

    /// 关闭会话
    pub fn shutdown(&self) {
        info!("Shutting down session {}", self.id);
        *self.status.write() = SessionStatus::Ended;
        let _ = self.command_sender.send(SessionCommand::Shutdown);
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.shutdown();
    }
}
