//! StreamBroker 配置

use std::net::SocketAddr;
use serde::{Deserialize, Serialize};

/// StreamBroker 配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrokerConfig {
    /// 组播监听地址
    pub multicast_addr: SocketAddr,
    
    /// 网络接口地址（用于加入组播组）
    pub interface_addr: String,
    
    /// WebSocket 信令服务地址
    pub signaling_addr: SocketAddr,
    
    /// Metrics 服务地址
    pub metrics_addr: SocketAddr,
    
    /// 帧缓冲区容量（帧数）
    pub frame_buffer_capacity: usize,
    
    /// 是否启用指标收集
    pub metrics_enabled: bool,
}

impl Default for BrokerConfig {
    fn default() -> Self {
        Self {
            multicast_addr: "239.255.0.1:5000".parse().unwrap(),
            interface_addr: "0.0.0.0".to_string(),
            signaling_addr: "0.0.0.0:8443".parse().unwrap(),
            metrics_addr: "0.0.0.0:9090".parse().unwrap(),
            frame_buffer_capacity: 90,
            metrics_enabled: true,
        }
    }
}

/// 流质量配置
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum StreamQuality {
    /// 低质量 - 适合低带宽
    Low,
    /// 中等质量 - 平衡
    Medium,
    /// 高质量 - 适合高速网络
    High,
}

impl StreamQuality {
    /// 获取下采样因子
    pub fn downsample_factor(&self) -> usize {
        match self {
            StreamQuality::Low => 4,
            StreamQuality::Medium => 2,
            StreamQuality::High => 1,
        }
    }

    /// 获取最大帧率
    pub fn max_fps(&self) -> u32 {
        match self {
            StreamQuality::Low => 15,
            StreamQuality::Medium => 30,
            StreamQuality::High => 30,
        }
    }

    /// 获取目标比特率（bps）
    pub fn target_bitrate(&self) -> u64 {
        match self {
            StreamQuality::Low => 4_000_000,
            StreamQuality::Medium => 8_000_000,
            StreamQuality::High => 15_000_000,
        }
    }
}

impl std::str::FromStr for StreamQuality {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "low" => Ok(StreamQuality::Low),
            "medium" => Ok(StreamQuality::Medium),
            "high" => Ok(StreamQuality::High),
            _ => Err(format!("Unknown quality: {}", s)),
        }
    }
}

/// 对等连接配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerConfig {
    /// 流质量
    pub quality: StreamQuality,
    /// 是否启用数据通道
    pub data_channel_enabled: bool,
    /// 最大缓冲延迟（毫秒）
    pub max_buffer_latency_ms: u32,
}

impl Default for PeerConfig {
    fn default() -> Self {
        Self {
            quality: StreamQuality::High,
            data_channel_enabled: true,
            max_buffer_latency_ms: 150,
        }
    }
}
