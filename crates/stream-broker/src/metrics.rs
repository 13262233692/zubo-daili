//! 指标收集和导出

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use warp::{Filter, Rejection, Reply};
use metrics::{counter, gauge, histogram, describe_counter, describe_gauge, describe_histogram, Unit};
use metrics_exporter_prometheus::PrometheusBuilder;
use tracing::*;
use anyhow::Result;

/// 指标收集器
pub struct MetricsCollector {
    frames_received: AtomicU64,
    frames_buffered: AtomicU64,
    frames_sent: AtomicU64,
    bytes_received: AtomicU64,
    bytes_sent: AtomicU64,
    peers_connected: AtomicU64,
    peers_disconnected: AtomicU64,
    current_peers: AtomicU64,
    current_fps: AtomicU64,
    current_latency_ms: AtomicU64,
}

impl MetricsCollector {
    /// 创建新的指标收集器
    pub fn new() -> Self {
        Self::register_metrics();
        
        Self {
            frames_received: AtomicU64::new(0),
            frames_buffered: AtomicU64::new(0),
            frames_sent: AtomicU64::new(0),
            bytes_received: AtomicU64::new(0),
            bytes_sent: AtomicU64::new(0),
            peers_connected: AtomicU64::new(0),
            peers_disconnected: AtomicU64::new(0),
            current_peers: AtomicU64::new(0),
            current_fps: AtomicU64::new(0),
            current_latency_ms: AtomicU64::new(0),
        }
    }

    /// 注册 Prometheus 指标
    fn register_metrics() {
        describe_counter!("streambroker_frames_received_total", Unit::Count, "Total number of frames received from multicast");
        describe_counter!("streambroker_frames_buffered_total", Unit::Count, "Total number of frames buffered");
        describe_counter!("streambroker_frames_sent_total", Unit::Count, "Total number of frames sent to peers");
        describe_counter!("streambroker_bytes_received_total", Unit::Bytes, "Total bytes received from multicast");
        describe_counter!("streambroker_bytes_sent_total", Unit::Bytes, "Total bytes sent to peers");
        describe_counter!("streambroker_peers_connected_total", Unit::Count, "Total number of peer connections");
        describe_counter!("streambroker_peers_disconnected_total", Unit::Count, "Total number of peer disconnections");
        
        describe_gauge!("streambroker_current_peers", Unit::Count, "Current number of connected peers");
        describe_gauge!("streambroker_current_fps", "Current frame rate");
        describe_gauge!("streambroker_current_latency_ms", Unit::Milliseconds, "Current end-to-end latency");
        
        describe_histogram!("streambroker_frame_processing_time_us", Unit::Microseconds, "Frame processing time distribution");
        describe_histogram!("streambroker_frame_size_bytes", Unit::Bytes, "Frame size distribution");
    }

    /// 记录接收到的帧
    pub fn record_frame_received(&self, size: usize, point_count: usize) {
        self.frames_received.fetch_add(1, Ordering::Relaxed);
        self.bytes_received.fetch_add(size as u64, Ordering::Relaxed);
        
        counter!("streambroker_frames_received_total", 1);
        counter!("streambroker_bytes_received_total", size as u64);
        histogram!("streambroker_frame_size_bytes", size as f64, "point_count" => point_count.to_string());
    }

    /// 记录缓冲的帧
    pub fn record_frame_buffered(&self, point_count: usize) {
        self.frames_buffered.fetch_add(1, Ordering::Relaxed);
        
        counter!("streambroker_frames_buffered_total", 1);
        gauge!("streambroker_buffered_points", point_count as f64);
    }

    /// 记录发送的帧
    pub fn record_frame_sent(&self, size: usize, peer_id: &str) {
        self.frames_sent.fetch_add(1, Ordering::Relaxed);
        self.bytes_sent.fetch_add(size as u64, Ordering::Relaxed);
        
        counter!("streambroker_frames_sent_total", 1, "peer" => peer_id.to_string());
        counter!("streambroker_bytes_sent_total", size as u64, "peer" => peer_id.to_string());
    }

    /// 记录对等方连接
    pub fn peer_connected(&self) {
        self.peers_connected.fetch_add(1, Ordering::Relaxed);
        let current = self.current_peers.fetch_add(1, Ordering::Relaxed) + 1;
        
        counter!("streambroker_peers_connected_total", 1);
        gauge!("streambroker_current_peers", current as f64);
    }

    /// 记录对等方断开
    pub fn peer_disconnected(&self) {
        self.peers_disconnected.fetch_add(1, Ordering::Relaxed);
        let current = self.current_peers.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |x| {
            if x > 0 { Some(x - 1) } else { None }
        }).unwrap_or(0);
        
        counter!("streambroker_peers_disconnected_total", 1);
        gauge!("streambroker_current_peers", current as f64);
    }

    /// 更新当前 FPS
    pub fn update_fps(&self, fps: f64) {
        self.current_fps.store(fps as u64, Ordering::Relaxed);
        gauge!("streambroker_current_fps", fps);
    }

    /// 更新延迟
    pub fn update_latency(&self, latency_ms: f64) {
        self.current_latency_ms.store(latency_ms as u64, Ordering::Relaxed);
        gauge!("streambroker_current_latency_ms", latency_ms);
    }

    /// 记录帧处理时间
    pub fn record_processing_time(&self, micros: u64) {
        histogram!("streambroker_frame_processing_time_us", micros as f64);
    }

    /// 获取统计快照
    pub fn snapshot(&self) -> MetricsSnapshot {
        MetricsSnapshot {
            frames_received: self.frames_received.load(Ordering::Relaxed),
            frames_buffered: self.frames_buffered.load(Ordering::Relaxed),
            frames_sent: self.frames_sent.load(Ordering::Relaxed),
            bytes_received: self.bytes_received.load(Ordering::Relaxed),
            bytes_sent: self.bytes_sent.load(Ordering::Relaxed),
            peers_connected: self.peers_connected.load(Ordering::Relaxed),
            peers_disconnected: self.peers_disconnected.load(Ordering::Relaxed),
            current_peers: self.current_peers.load(Ordering::Relaxed),
            current_fps: self.current_fps.load(Ordering::Relaxed),
            current_latency_ms: self.current_latency_ms.load(Ordering::Relaxed),
        }
    }
}

impl Default for MetricsCollector {
    fn default() -> Self {
        Self::new()
    }
}

/// 指标快照
#[derive(Debug, Clone, serde::Serialize)]
pub struct MetricsSnapshot {
    pub frames_received: u64,
    pub frames_buffered: u64,
    pub frames_sent: u64,
    pub bytes_received: u64,
    pub bytes_sent: u64,
    pub peers_connected: u64,
    pub peers_disconnected: u64,
    pub current_peers: u64,
    pub current_fps: u64,
    pub current_latency_ms: u64,
}

/// Prometheus 指标导出器
pub struct MetricsExporter {
    metrics: Arc<MetricsCollector>,
    addr: std::net::SocketAddr,
}

impl MetricsExporter {
    /// 创建新的指标导出器
    pub fn new(metrics: Arc<MetricsCollector>, addr: std::net::SocketAddr) -> Self {
        Self { metrics, addr }
    }

    /// 运行指标导出器
    pub async fn run(self) -> Result<()> {
        info!("Starting metrics exporter on {}", self.addr);

        let builder = PrometheusBuilder::new();
        let handle = builder.install_recorder()?;

        let metrics_route = warp::path("metrics")
            .map(move || {
                let metrics_text = handle.render();
                warp::reply::with_header(
                    metrics_text,
                    "Content-Type",
                    "text/plain; version=0.0.4",
                )
            });

        let metrics_clone = self.metrics.clone();
        let snapshot_route = warp::path("api")
            .and(warp::path("metrics"))
            .and(warp::path::end())
            .and(warp::get())
            .and(warp::any().map(move || metrics_clone.clone()))
            .and_then(handle_metrics_snapshot);

        let routes = metrics_route.or(snapshot_route);

        warp::serve(routes).run(self.addr).await;

        Ok(())
    }
}

async fn handle_metrics_snapshot(
    metrics: Arc<MetricsCollector>,
) -> Result<impl Reply, Rejection> {
    let snapshot = metrics.snapshot();
    Ok(warp::reply::json(&snapshot))
}
