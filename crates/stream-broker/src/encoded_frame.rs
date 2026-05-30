//! 预编码帧 - 避免重复序列化和压缩
//!
//! 核心优化：对每一帧原始点云数据，按质量等级预编码一次，
//! 所有相同质量的 peer 共享同一份编码后的数据，通过 Bytes 引用计数实现零拷贝。

use std::collections::HashMap;
use std::sync::Arc;
use bytes::Bytes;
use parking_lot::RwLock;
use tracing::*;
use serde::{Serialize, Deserialize};

use ply_parser::{PointCloudFrame, compression::compress_frame_with_stats};
use crate::config::StreamQuality;

/// 魔法数字 - SURG
const MAGIC_NUMBER: u32 = 0x53555247;

/// 预编码后的帧数据
/// 所有数据都已序列化并压缩，可以直接通过网络发送
#[derive(Debug, Clone)]
pub struct EncodedFrame {
    /// 帧编号
    pub frame_number: u32,
    /// 时间戳
    pub timestamp: f64,
    /// 原始点数（下采样前）
    pub original_point_count: usize,
    /// 编码后的质量等级
    pub quality: StreamQuality,
    /// 编码并压缩后的数据（包含消息头）
    /// 格式: MAGIC(4) + length(4) + compressed_data
    pub data: Bytes,
    /// 未压缩大小（用于统计）
    pub uncompressed_size: usize,
    /// 压缩后大小（用于统计）
    pub compressed_size: usize,
}

impl EncodedFrame {
    /// 获取可以直接发送的字节切片
    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }

    /// 获取总字节数
    #[inline]
    pub fn len(&self) -> usize {
        self.data.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
}

/// 帧编码器 - 负责将原始点云帧预编码为不同质量等级
pub struct FrameEncoder {
    /// 缓存最近的编码结果（帧号 -> 质量 -> EncodedFrame）
    /// 避免同一帧被重复编码
    cache: RwLock<HashMap<u32, HashMap<StreamQuality, Arc<EncodedFrame>>>>,
    /// 最大缓存帧数
    max_cache_frames: usize,
}

impl FrameEncoder {
    /// 创建新的帧编码器
    pub fn new(max_cache_frames: usize) -> Self {
        Self {
            cache: RwLock::new(HashMap::new()),
            max_cache_frames,
        }
    }

    /// 编码单个质量等级的帧
    pub fn encode(
        &self,
        frame: &PointCloudFrame,
        quality: StreamQuality,
    ) -> Arc<EncodedFrame> {
        let frame_number = frame.frame_number;

        if let Some(cached) = self
            .cache
            .read()
            .get(&frame_number)
            .and_then(|m| m.get(&quality))
        {
            return cached.clone();
        }

        let encoded = self.encode_internal(frame, quality);
        let encoded_arc = Arc::new(encoded);

        let mut cache = self.cache.write();
        let entry = cache.entry(frame_number).or_insert_with(HashMap::new);
        entry.insert(quality, encoded_arc.clone());

        if cache.len() > self.max_cache_frames {
            let oldest = *cache.keys().min().unwrap_or(&0);
            cache.remove(&oldest);
        }

        encoded_arc
    }

    /// 一次性编码所有质量等级
    pub fn encode_all_qualities(
        &self,
        frame: &PointCloudFrame,
    ) -> HashMap<StreamQuality, Arc<EncodedFrame>> {
        let frame_number = frame.frame_number;
        let mut results = HashMap::new();
        let qualities = [StreamQuality::Low, StreamQuality::Medium, StreamQuality::High];

        let cache_read = self.cache.read();
        if let Some(existing) = cache_read.get(&frame_number) {
            for quality in qualities.iter() {
                if let Some(enc) = existing.get(quality) {
                    results.insert(*quality, enc.clone());
                }
            }
            drop(cache_read);

            for quality in qualities.iter() {
                if !results.contains_key(quality) {
                    let encoded = self.encode_internal(frame, *quality);
                    let encoded_arc = Arc::new(encoded);
                    results.insert(*quality, encoded_arc.clone());
                    
                    let mut cache = self.cache.write();
                    let entry = cache.entry(frame_number).or_insert_with(HashMap::new);
                    entry.insert(*quality, encoded_arc);
                }
            }
        } else {
            drop(cache_read);
            
            for quality in qualities.iter() {
                let encoded = self.encode_internal(frame, *quality);
                let encoded_arc = Arc::new(encoded);
                results.insert(*quality, encoded_arc.clone());
            }

            let mut cache = self.cache.write();
            cache.insert(frame_number, results.clone());
            
            while cache.len() > self.max_cache_frames {
                let oldest = *cache.keys().min().unwrap_or(&0);
                cache.remove(&oldest);
            }
        }

        results
    }

    /// 内部编码实现
    fn encode_internal(
        &self,
        frame: &PointCloudFrame,
        quality: StreamQuality,
    ) -> EncodedFrame {
        let original_point_count = frame.point_count();
        
        let processed = if quality.downsample_factor() > 1 {
            frame.downsample(quality.downsample_factor())
        } else {
            frame.clone()
        };

        let frame_data = processed.to_bytes();
        let uncompressed_size = frame_data.len();

        let (compressed_data, stats) = match compress_frame_with_stats(&frame_data) {
            Ok((data, stats)) => {
                trace!(
                    "Frame #{} quality={:?} compressed: {} -> {} bytes (ratio: {:.2}x)",
                    frame.frame_number,
                    quality,
                    stats.original_size,
                    stats.compressed_size,
                    stats.ratio
                );
                (data, stats)
            }
            Err(e) => {
                warn!("Frame compression failed: {}, using raw data", e);
                (frame_data.clone(), ply_parser::compression::CompressionStats {
                    original_size: frame_data.len(),
                    compressed_size: frame_data.len(),
                    ratio: 1.0,
                    time_us: 0,
                })
            }
        };

        let mut message = Vec::with_capacity(compressed_data.len() + 8);
        message.extend_from_slice(&MAGIC_NUMBER.to_le_bytes());
        message.extend_from_slice(&(compressed_data.len() as u32).to_le_bytes());
        message.extend_from_slice(&compressed_data);

        EncodedFrame {
            frame_number: frame.frame_number,
            timestamp: frame.timestamp,
            original_point_count,
            quality,
            data: Bytes::from(message),
            uncompressed_size,
            compressed_size: stats.compressed_size,
        }
    }

    /// 清除缓存
    pub fn clear_cache(&self) {
        self.cache.write().clear();
    }

    /// 获取缓存大小
    pub fn cache_size(&self) -> usize {
        self.cache.read().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ply_parser::{PointXYZRGB, PlyHeader, PlyFormat, Property, PropertyType};

    fn create_test_frame(point_count: usize) -> PointCloudFrame {
        let mut points = Vec::with_capacity(point_count);
        for i in 0..point_count {
            let t = i as f32 / point_count as f32;
            points.push(PointXYZRGB {
                x: t * 2.0 - 1.0,
                y: (t * 2.0 - 1.0) * 0.5,
                z: t * 3.0,
                r: (t * 255.0) as u8,
                g: ((1.0 - t) * 255.0) as u8,
                b: 128,
                a: 255,
            });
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

        PointCloudFrame::new(header, points, 12345.678, 42)
    }

    #[test]
    fn test_encode_single_quality() {
        let encoder = FrameEncoder::new(10);
        let frame = create_test_frame(1000);
        
        let encoded = encoder.encode(&frame, StreamQuality::High);
        
        assert_eq!(encoded.frame_number, 42);
        assert_eq!(encoded.quality, StreamQuality::High);
        assert_eq!(encoded.original_point_count, 1000);
        assert!(encoded.len() > 8);
        
        let data = encoded.as_bytes();
        let magic = u32::from_le_bytes(data[0..4].try_into().unwrap());
        assert_eq!(magic, MAGIC_NUMBER);
    }

    #[test]
    fn test_encode_all_qualities() {
        let encoder = FrameEncoder::new(10);
        let frame = create_test_frame(1000);
        
        let all = encoder.encode_all_qualities(&frame);
        
        assert_eq!(all.len(), 3);
        assert!(all.contains_key(&StreamQuality::Low));
        assert!(all.contains_key(&StreamQuality::Medium));
        assert!(all.contains_key(&StreamQuality::High));
        
        let low = all.get(&StreamQuality::Low).unwrap();
        let high = all.get(&StreamQuality::High).unwrap();
        assert!(low.data.len() <= high.data.len());
    }

    #[test]
    fn test_cache_hit() {
        let encoder = FrameEncoder::new(10);
        let frame = create_test_frame(1000);
        
        let encoded1 = encoder.encode(&frame, StreamQuality::High);
        let encoded2 = encoder.encode(&frame, StreamQuality::High);
        
        assert!(Arc::ptr_eq(&encoded1, &encoded2));
    }

    #[test]
    fn test_cache_eviction() {
        let encoder = FrameEncoder::new(2);
        
        for i in 0..5 {
            let mut frame = create_test_frame(100);
            frame.frame_number = i;
            encoder.encode(&frame, StreamQuality::High);
        }
        
        assert!(encoder.cache_size() <= 2);
    }

    #[test]
    fn test_downsample_sizes() {
        let encoder = FrameEncoder::new(10);
        let frame = create_test_frame(8000);
        
        let all = encoder.encode_all_qualities(&frame);
        
        let low = all.get(&StreamQuality::Low).unwrap();
        let medium = all.get(&StreamQuality::Medium).unwrap();
        let high = all.get(&StreamQuality::High).unwrap();
        
        assert!(low.compressed_size < medium.compressed_size);
        assert!(medium.compressed_size < high.compressed_size);
    }
}
