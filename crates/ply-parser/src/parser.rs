use crate::error::*;
use crate::frame::*;
use crate::point::*;
use bytes::{Buf, BytesMut};
use parking_lot::RwLock;
use std::collections::VecDeque;

/// 流式 PLY 解析器 - 处理不完整的帧数据
#[derive(Debug)]
pub struct StreamParser {
    buffer: RwLock<BytesMut>,
    pending_frames: RwLock<VecDeque<PointCloudFrame>>,
    frame_counter: u32,
}

impl StreamParser {
    /// 创建新的流解析器
    pub fn new() -> Self {
        Self {
            buffer: RwLock::new(BytesMut::with_capacity(10 * 1024 * 1024)),
            pending_frames: RwLock::new(VecDeque::new()),
            frame_counter: 0,
        }
    }

    /// 接收新数据
    pub fn feed(&self, data: &[u8]) {
        let mut buffer = self.buffer.write();
        buffer.extend_from_slice(data);
    }

    /// 尝试解析帧
    pub fn try_parse(&mut self) -> Result<Option<PointCloudFrame>> {
        let mut buffer = self.buffer.get_mut();
        
        if buffer.len() < 4 {
            return Ok(None);
        }
        
        if !buffer.starts_with(b"ply") {
            let idx = buffer.windows(3)
                .position(|w| w == b"ply")
                .unwrap_or(buffer.len());
            
            buffer.advance(idx);
            return Ok(None);
        }
        
        use crate::header::PlyHeader;
        match PlyHeader::parse(buffer) {
            Ok((header, header_size)) => {
                let point_stride = header.calculate_point_stride();
                let total_size = header_size + header.vertex_count * point_stride;
                
                if buffer.len() < total_size {
                    return Ok(None);
                }
                
                let frame_data = buffer.split_to(total_size);
                let parser = crate::PlyParser::new(&frame_data)?;
                let points = parser.parse_points(&frame_data)?.to_vec();
                
                self.frame_counter += 1;
                let timestamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs_f64();
                
                let frame = PointCloudFrame::new(
                    header,
                    points,
                    timestamp,
                    self.frame_counter,
                );
                
                Ok(Some(frame))
            }
            Err(ParserError::IncompleteData { .. }) => Ok(None),
            Err(e) => {
                buffer.advance(1);
                Err(e)
            }
        }
    }

    /// 获取所有可用的帧
    pub fn drain_frames(&mut self) -> Vec<PointCloudFrame> {
        let mut frames = Vec::new();
        while let Ok(Some(frame)) = self.try_parse() {
            frames.push(frame);
        }
        frames
    }

    /// 清空缓冲区
    pub fn clear(&mut self) {
        self.buffer.get_mut().clear();
        self.pending_frames.get_mut().clear();
    }

    /// 获取缓冲区大小
    pub fn buffer_size(&self) -> usize {
        self.buffer.read().len()
    }
}

impl Default for StreamParser {
    fn default() -> Self {
        Self::new()
    }
}

/// 点云帧验证器
pub struct FrameValidator {
    max_points: usize,
    min_points: usize,
    expected_stride: usize,
}

impl FrameValidator {
    pub fn new(max_points: usize, min_points: usize) -> Self {
        Self {
            max_points,
            min_points,
            expected_stride: std::mem::size_of::<PointXYZRGB>(),
        }
    }

    /// 验证帧是否有效
    pub fn validate(&self, frame: &PointCloudFrame) -> std::result::Result<(), String> {
        if frame.points.len() < self.min_points {
            return Err(format!(
                "Point count {} below minimum {}",
                frame.points.len(),
                self.min_points
            ));
        }
        
        if frame.points.len() > self.max_points {
            return Err(format!(
                "Point count {} exceeds maximum {}",
                frame.points.len(),
                self.max_points
            ));
        }
        
        let stride = frame.header.calculate_point_stride();
        if stride != self.expected_stride {
            return Err(format!(
                "Unexpected point stride {}, expected {}",
                stride,
                self.expected_stride
            ));
        }
        
        for (i, point) in frame.points.iter().enumerate() {
            if point.x.is_nan() || point.y.is_nan() || point.z.is_nan() {
                return Err(format!("NaN value at point {}", i));
            }
            if point.x.is_infinite() || point.y.is_infinite() || point.z.is_infinite() {
                return Err(format!("Infinite value at point {}", i));
            }
        }
        
        Ok(())
    }
}
