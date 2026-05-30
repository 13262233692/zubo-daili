use crate::header::*;
use crate::point::*;
use serde::{Deserialize, Serialize};

/// 点云帧 - 包含完整的一帧点云数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PointCloudFrame {
    pub header: PlyHeader,
    pub points: Vec<PointXYZRGB>,
    pub timestamp: f64,
    pub frame_number: u32,
    pub compressed_size: Option<usize>,
    pub checksum: u32,
}

impl PointCloudFrame {
    /// 创建新的点云帧
    pub fn new(
        header: PlyHeader,
        points: Vec<PointXYZRGB>,
        timestamp: f64,
        frame_number: u32,
    ) -> Self {
        let checksum = 0;
        Self {
            header,
            points,
            timestamp,
            frame_number,
            compressed_size: None,
            checksum,
        }
    }

    /// 获取点数量
    pub fn point_count(&self) -> usize {
        self.points.len()
    }

    /// 计算未压缩的字节大小
    pub fn uncompressed_size(&self) -> usize {
        self.points.len() * std::mem::size_of::<PointXYZRGB>()
    }

    /// 序列化为二进制数据（用于传输）
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut data = Vec::with_capacity(self.uncompressed_size() + 64);
        
        data.extend_from_slice(&self.frame_number.to_le_bytes());
        data.extend_from_slice(&self.timestamp.to_le_bytes());
        data.extend_from_slice(&(self.points.len() as u32).to_le_bytes());
        
        for point in &self.points {
            data.extend_from_slice(point.as_bytes());
        }
        
        data
    }

    /// 从二进制数据反序列化
    pub fn from_bytes(data: &[u8]) -> Option<Self> {
        if data.len() < 16 {
            return None;
        }
        
        let frame_number = u32::from_le_bytes(data[0..4].try_into().ok()?);
        let timestamp = f64::from_le_bytes(data[8..16].try_into().ok()?);
        let point_count = u32::from_le_bytes(data[16..20].try_into().ok()?) as usize;
        
        let expected_size = 20 + point_count * std::mem::size_of::<PointXYZRGB>();
        if data.len() < expected_size {
            return None;
        }
        
        let mut points = Vec::with_capacity(point_count);
        let point_data = &data[20..];
        
        for i in 0..point_count {
            let offset = i * std::mem::size_of::<PointXYZRGB>();
            let point = PointXYZRGB::from_bytes(
                &point_data[offset..offset + std::mem::size_of::<PointXYZRGB>()]
            )?;
            points.push(*point);
        }
        
        let header = PlyHeader {
            format: PlyFormat::BinaryLittleEndian,
            version: "1.0".to_string(),
            vertex_count: point_count,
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
        
        Some(Self {
            header,
            points,
            timestamp,
            frame_number,
            compressed_size: None,
            checksum: 0,
        })
    }

    /// 将点云数据转换为 Three.js 可用的格式
    pub fn to_threejs_buffer(&self) -> (Vec<f32>, Vec<u8>) {
        let mut positions = Vec::with_capacity(self.points.len() * 3);
        let mut colors = Vec::with_capacity(self.points.len() * 3);
        
        for point in &self.points {
            positions.push(point.x);
            positions.push(point.y);
            positions.push(point.z);
            colors.push(point.r);
            colors.push(point.g);
            colors.push(point.b);
        }
        
        (positions, colors)
    }

    /// 下采样点云（减少点数用于低带宽）
    pub fn downsample(&self, factor: usize) -> Self {
        if factor <= 1 {
            return self.clone();
        }
        
        let points: Vec<PointXYZRGB> = self.points
            .iter()
            .step_by(factor)
            .copied()
            .collect();
        
        let mut header = self.header.clone();
        header.vertex_count = points.len();
        
        Self {
            header,
            points,
            timestamp: self.timestamp,
            frame_number: self.frame_number,
            compressed_size: self.compressed_size,
            checksum: self.checksum,
        }
    }

    /// 应用空间过滤 - 只保留指定范围内的点
    pub fn filter_bounds(&self, min_x: f32, max_x: f32, min_y: f32, max_y: f32, min_z: f32, max_z: f32) -> Self {
        let points: Vec<PointXYZRGB> = self.points
            .iter()
            .filter(|p| {
                p.x >= min_x && p.x <= max_x &&
                p.y >= min_y && p.y <= max_y &&
                p.z >= min_z && p.z <= max_z
            })
            .copied()
            .collect();
        
        let mut header = self.header.clone();
        header.vertex_count = points.len();
        
        Self {
            header,
            points,
            timestamp: self.timestamp,
            frame_number: self.frame_number,
            compressed_size: self.compressed_size,
            checksum: self.checksum,
        }
    }
}

/// 帧统计信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrameStats {
    pub frame_number: u32,
    pub timestamp: f64,
    pub point_count: usize,
    pub original_size: usize,
    pub compressed_size: usize,
    pub compression_ratio: f32,
    pub parse_time_us: u64,
    pub transmission_delay_ms: f64,
}
