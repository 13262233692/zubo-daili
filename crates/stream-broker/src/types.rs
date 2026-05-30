//! 共享类型定义

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// 会话 ID
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SessionId(pub String);

impl From<Uuid> for SessionId {
    fn from(uuid: Uuid) -> Self {
        SessionId(uuid.to_string())
    }
}

impl std::fmt::Display for SessionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// 会话状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    /// 等待中 - 没有连接的对等方
    Waiting,
    /// 直播中 - 正在传输
    Live,
    /// 已结束
    Ended,
}

/// 会话信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionInfo {
    pub id: String,
    pub title: String,
    pub status: SessionStatus,
    pub peer_count: usize,
    pub current_fps: f64,
    pub latest_frame_number: u32,
    pub buffer_size: usize,
    pub created_at: f64,
}

/// 流统计信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamStats {
    pub session_id: String,
    pub current_fps: f64,
    pub target_fps: u32,
    pub total_frames: u64,
    pub total_bytes: u64,
    pub average_bitrate: f64,
    pub current_latency_ms: f64,
    pub jitter_ms: f64,
    pub packet_loss_percent: f64,
    pub connected_peers: usize,
    pub buffer_health: f64,
}

/// 流控制命令
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum ControlCommand {
    /// 请求关键帧
    RequestKeyFrame,
    /// 暂停流
    Pause,
    /// 恢复流
    Resume,
    /// 调整质量
    SetQuality {
        quality: String,
    },
    /// 调整帧率限制
    SetFpsLimit {
        fps: u32,
    },
    /// 重置连接
    ResetConnection,
}

/// 控制响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControlResponse {
    pub success: bool,
    pub command: String,
    pub message: Option<String>,
}
