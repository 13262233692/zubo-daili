//! 组播接收器 - 接收深度相机阵列的点云流

use std::net::{SocketAddr, Ipv4Addr};
use std::sync::Arc;
use tokio::net::UdpSocket;
use flume::Sender;
use tracing::*;
use anyhow::{anyhow, Result};
use bytes::BytesMut;
use ply_parser::{StreamParser, PointCloudFrame};
use crate::types::SessionId;

/// 组播接收器
pub struct MulticastReceiver {
    multicast_addr: SocketAddr,
    interface_addr: String,
    buffer_size: usize,
}

impl MulticastReceiver {
    /// 创建新的组播接收器
    pub fn new(
        multicast_addr: SocketAddr,
        interface_addr: String,
    ) -> Result<Self> {
        if !multicast_addr.ip().is_multicast() {
            return Err(anyhow!("Address {} is not a multicast address", multicast_addr.ip()));
        }

        Ok(Self {
            multicast_addr,
            interface_addr,
            buffer_size: 64 * 1024 * 1024,
        })
    }

    /// 运行接收器
    pub async fn run(
        self,
        frame_sender: Sender<(SessionId, Arc<PointCloudFrame>)>,
    ) -> Result<()> {
        info!("Starting multicast receiver on {}", self.multicast_addr);

        let socket = self.create_socket().await?;
        let mut buf = BytesMut::with_capacity(self.buffer_size);
        let mut parser = StreamParser::new();
        
        info!("Multicast receiver ready, waiting for data...");

        loop {
            buf.resize(self.buffer_size, 0);
            
            let (len, addr) = match socket.recv_from(&mut buf).await {
                Ok(result) => result,
                Err(e) => {
                    error!("Failed to receive from multicast: {}", e);
                    tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
                    continue;
                }
            };

            trace!("Received {} bytes from {}", len, addr);
            
            parser.feed(&buf[..len]);
            
            let frames = parser.drain_frames();
            for frame in frames {
                debug!(
                    "Parsed frame #{} with {} points, size: {} bytes",
                    frame.frame_number,
                    frame.point_count(),
                    frame.uncompressed_size()
                );

                let session_id = SessionId::from(uuid::Uuid::new_v4());
                let frame_arc = Arc::new(frame);
                
                if let Err(e) = frame_sender.send((session_id, frame_arc)) {
                    error!("Failed to send frame to broker: {}", e);
                }
            }
        }
    }

    /// 创建 UDP 组播套接字
    async fn create_socket(&self) -> Result<UdpSocket> {
        let multicast_ip = match self.multicast_addr.ip() {
            std::net::IpAddr::V4(ip) => ip,
            _ => return Err(anyhow!("Only IPv4 multicast is supported")),
        };

        let interface_ip: Ipv4Addr = if self.interface_addr == "0.0.0.0" {
            Ipv4Addr::UNSPECIFIED
        } else {
            self.interface_addr
                .parse()
                .map_err(|e| anyhow!("Invalid interface address: {}", e))?
        };

        let socket = UdpSocket::bind(format!("0.0.0.0:{}", self.multicast_addr.port())).await?;
        
        socket.join_multicast_v4(multicast_ip, interface_ip)?;
        
        socket.set_multicast_loop_v4(true)?;
        socket.set_multicast_ttl_v4(64)?;
        
        info!(
            "Joined multicast group {} on interface {}",
            multicast_ip,
            interface_ip
        );

        Ok(socket)
    }
}

/// 组播发送器 - 用于测试和模拟
pub struct MulticastSender {
    socket: UdpSocket,
    target_addr: SocketAddr,
}

impl MulticastSender {
    /// 创建新的组播发送器
    pub async fn new(target_addr: SocketAddr, ttl: u32) -> Result<Self> {
        let socket = UdpSocket::bind("0.0.0.0:0").await?;
        socket.set_multicast_ttl_v4(ttl)?;
        
        Ok(Self {
            socket,
            target_addr,
        })
    }

    /// 发送数据
    pub async fn send(&self, data: &[u8]) -> Result<usize> {
        let len = self.socket.send_to(data, self.target_addr).await?;
        Ok(len)
    }

    /// 获取套接字引用
    pub fn socket(&self) -> &UdpSocket {
        &self.socket
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_multicast_send_receive() {
        let multicast_addr: SocketAddr = "239.255.1.1:6000".parse().unwrap();
        
        let (sender, receiver) = flume::unbounded();
        
        let receiver_handle = tokio::spawn(async move {
            let rx = MulticastReceiver::new(multicast_addr, "127.0.0.1".to_string()).unwrap();
            tokio::time::timeout(
                tokio::time::Duration::from_secs(5),
                rx.run(sender)
            ).await.ok();
        });

        tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
        
        let tx = MulticastSender::new(multicast_addr, 1).await.unwrap();
        
        let header = b"ply\nformat binary_little_endian 1.0\nelement vertex 1\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nproperty uchar alpha\nend_header\n";
        let point = [1.0f32.to_le_bytes(), 2.0f32.to_le_bytes(), 3.0f32.to_le_bytes(), 
                     [255u8, 0, 0, 255]].concat();
        
        let mut data = header.to_vec();
        data.extend_from_slice(&point);
        
        tx.send(&data).await.unwrap();
        
        tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
        
        let _ = receiver.recv_async().await;
    }
}
