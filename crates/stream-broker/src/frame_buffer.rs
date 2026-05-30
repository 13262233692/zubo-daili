//! 帧缓冲区 - 环形缓冲区实现

use parking_lot::RwLock;
use std::collections::VecDeque;
use ply_parser::PointCloudFrame;
use tracing::*;

/// 环形帧缓冲区
pub struct FrameBuffer {
    capacity: usize,
    frames: RwLock<VecDeque<PointCloudFrame>>,
    latest_frame_number: RwLock<u32>,
}

impl FrameBuffer {
    /// 创建新的帧缓冲区
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            frames: RwLock::new(VecDeque::with_capacity(capacity)),
            latest_frame_number: RwLock::new(0),
        }
    }

    /// 推入新帧
    pub fn push(&self, frame: PointCloudFrame) {
        let mut frames = self.frames.write();
        
        if frames.len() >= self.capacity {
            frames.pop_front();
        }
        
        *self.latest_frame_number.write() = frame.frame_number;
        frames.push_back(frame);
    }

    /// 获取最新的帧
    pub fn latest(&self) -> Option<PointCloudFrame> {
        self.frames.read().back().cloned()
    }

    /// 获取指定帧号的帧
    pub fn get_by_frame_number(&self, frame_number: u32) -> Option<PointCloudFrame> {
        self.frames
            .read()
            .iter()
            .find(|f| f.frame_number == frame_number)
            .cloned()
    }

    /// 获取最近 N 帧
    pub fn get_recent(&self, count: usize) -> Vec<PointCloudFrame> {
        let frames = self.frames.read();
        let start = frames.len().saturating_sub(count);
        frames.range(start..).cloned().collect()
    }

    /// 获取指定时间范围内的帧
    pub fn get_by_time_range(&self, start_time: f64, end_time: f64) -> Vec<PointCloudFrame> {
        self.frames
            .read()
            .iter()
            .filter(|f| f.timestamp >= start_time && f.timestamp <= end_time)
            .cloned()
            .collect()
    }

    /// 获取当前帧数量
    pub fn len(&self) -> usize {
        self.frames.read().len()
    }

    /// 是否为空
    pub fn is_empty(&self) -> bool {
        self.frames.read().is_empty()
    }

    /// 获取容量
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// 获取最新帧号
    pub fn latest_frame_number(&self) -> u32 {
        *self.latest_frame_number.read()
    }

    /// 计算当前帧率（基于最近 30 帧）
    pub fn current_fps(&self) -> f64 {
        let frames = self.frames.read();
        if frames.len() < 2 {
            return 0.0;
        }

        let recent_count = std::cmp::min(frames.len(), 30);
        let start_idx = frames.len() - recent_count;
        
        let start_time = frames[start_idx].timestamp;
        let end_time = frames[frames.len() - 1].timestamp;
        
        if end_time <= start_time {
            return 0.0;
        }

        (recent_count - 1) as f64 / (end_time - start_time)
    }

    /// 清空缓冲区
    pub fn clear(&self) {
        self.frames.write().clear();
        *self.latest_frame_number.write() = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ply_parser::{PlyHeader, PlyFormat, Property, PropertyType, PointXYZRGB};

    fn create_test_frame(frame_number: u32) -> PointCloudFrame {
        let header = PlyHeader {
            format: PlyFormat::BinaryLittleEndian,
            version: "1.0".to_string(),
            vertex_count: 100,
            face_count: 0,
            vertex_properties: vec![
                Property::new("x", PropertyType::Float),
                Property::new("y", PropertyType::Float),
                Property::new("z", PropertyType::Float),
                Property::new("red", PropertyType::UChar),
                Property::new("green", PropertyType::UChar),
                Property::new("blue", PropertyType::UChar),
                Property::new("alpha", PropertyType::UChar),
            ],
            face_properties: Vec::new(),
            comments: Vec::new(),
        };

        let points: Vec<PointXYZRGB> = (0..100)
            .map(|i| PointXYZRGB::new(
                i as f32 * 0.01,
                i as f32 * 0.02,
                i as f32 * 0.03,
                255,
                128,
                64,
                255,
            ))
            .collect();

        PointCloudFrame::new(
            header,
            points,
            frame_number as f64 * 0.033,
            frame_number,
        )
    }

    #[test]
    fn test_push_and_latest() {
        let buffer = FrameBuffer::new(10);
        
        for i in 0..5 {
            buffer.push(create_test_frame(i));
        }
        
        assert_eq!(buffer.len(), 5);
        assert_eq!(buffer.latest().unwrap().frame_number, 4);
    }

    #[test]
    fn test_ring_behavior() {
        let buffer = FrameBuffer::new(5);
        
        for i in 0..10 {
            buffer.push(create_test_frame(i));
        }
        
        assert_eq!(buffer.len(), 5);
        assert_eq!(buffer.latest().unwrap().frame_number, 9);
        
        let frames = buffer.get_recent(5);
        assert_eq!(frames[0].frame_number, 5);
        assert_eq!(frames[4].frame_number, 9);
    }

    #[test]
    fn test_get_by_frame_number() {
        let buffer = FrameBuffer::new(10);
        
        for i in 0..10 {
            buffer.push(create_test_frame(i));
        }
        
        let frame = buffer.get_by_frame_number(5).unwrap();
        assert_eq!(frame.frame_number, 5);
        
        assert!(buffer.get_by_frame_number(100).is_none());
    }

    #[test]
    fn test_fps_calculation() {
        let buffer = FrameBuffer::new(10);
        
        for i in 0..10 {
            let mut frame = create_test_frame(i);
            frame.timestamp = i as f64 * 0.033;
            buffer.push(frame);
        }
        
        let fps = buffer.current_fps();
        assert!(fps > 25.0 && fps < 35.0);
    }
}
