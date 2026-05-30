//! StreamBroker 主程序入口

use clap::Parser;
use stream_broker::{BrokerConfig, StreamBroker};
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;
use std::net::SocketAddr;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// 组播监听地址
    #[arg(long, default_value = "239.255.0.1:5000")]
    multicast_addr: SocketAddr,

    /// 网络接口地址
    #[arg(long, default_value = "0.0.0.0")]
    interface_addr: String,

    /// WebSocket 信令服务地址
    #[arg(long, default_value = "0.0.0.0:8443")]
    signaling_addr: SocketAddr,

    /// Metrics 服务地址
    #[arg(long, default_value = "0.0.0.0:9090")]
    metrics_addr: SocketAddr,

    /// 帧缓冲区容量（帧数）
    #[arg(long, default_value_t = 90)]
    frame_buffer_capacity: usize,

    /// 启用指标收集
    #[arg(long, default_value_t = true)]
    metrics_enabled: bool,

    /// 日志级别
    #[arg(long, default_value = "info")]
    log_level: String,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    let log_level = match args.log_level.to_lowercase().as_str() {
        "trace" => Level::TRACE,
        "debug" => Level::DEBUG,
        "info" => Level::INFO,
        "warn" => Level::WARN,
        "error" => Level::ERROR,
        _ => Level::INFO,
    };

    let subscriber = FmtSubscriber::builder()
        .with_max_level(log_level)
        .with_target(true)
        .with_thread_ids(true)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    info!("Starting SurgiXR StreamBroker...");
    info!("Multicast address: {}", args.multicast_addr);
    info!("Signaling address: {}", args.signaling_addr);
    info!("Metrics address: {}", args.metrics_addr);
    info!("Frame buffer capacity: {} frames", args.frame_buffer_capacity);

    let config = BrokerConfig {
        multicast_addr: args.multicast_addr,
        interface_addr: args.interface_addr,
        signaling_addr: args.signaling_addr,
        metrics_addr: args.metrics_addr,
        frame_buffer_capacity: args.frame_buffer_capacity,
        metrics_enabled: args.metrics_enabled,
    };

    let broker = StreamBroker::new(config);
    broker.start().await?;

    info!("StreamBroker running. Press Ctrl+C to stop.");
    
    tokio::signal::ctrl_c().await?;
    
    info!("Shutting down...");
    broker.shutdown();
    
    tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
    info!("Shutdown complete.");

    Ok(())
}
