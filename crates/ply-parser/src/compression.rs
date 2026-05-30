use crate::error::*;
use lz4_flex::{compress_prepend_size, decompress_size_prepended};

/// LZ4 压缩配置
#[derive(Debug, Clone, Copy)]
pub struct CompressionConfig {
    pub level: u32,
    pub enabled: bool,
}

impl Default for CompressionConfig {
    fn default() -> Self {
        Self {
            level: 9,
            enabled: true,
        }
    }
}

/// 压缩帧数据
pub fn compress_frame(data: &[u8]) -> Result<Vec<u8>> {
    compress_frame_with_config(data, &CompressionConfig::default())
}

/// 使用指定配置压缩帧数据
pub fn compress_frame_with_config(data: &[u8], config: &CompressionConfig) -> Result<Vec<u8>> {
    if !config.enabled {
        return Ok(data.to_vec());
    }
    
    let compressed = compress_prepend_size(data);
    
    if compressed.len() >= data.len() {
        Ok(data.to_vec())
    } else {
        Ok(compressed)
    }
}

/// 解压缩帧数据
pub fn decompress_frame(data: &[u8]) -> Result<Vec<u8>> {
    decompress_size_prepended(data)
        .map_err(|e| ParserError::DecompressionError(e.to_string()))
}

/// 尝试检测数据是否已压缩（lz4_flex compress_prepend_size 格式）
/// 格式: 前4字节为原始数据大小(小端)，后续为LZ4压缩数据
pub fn is_compressed(data: &[u8]) -> bool {
    if data.len() < 4 {
        return false;
    }
    
    let size = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
    
    // 启发式检查：点云帧大小通常在 1KB 到 100MB 之间
    if size < 1024 || size > 100_000_000 {
        return false;
    }
    
    // 压缩后的数据长度应该是 4 + 压缩字节数
    // 由于压缩后大小 < 原始大小，所以 data.len() - 4 < size
    // 即 data.len() < size + 4
    // 这总是成立的，所以我们只需要检查大小是否在合理范围内
    
    // 额外检查：压缩后的数据长度至少应该有一些字节
    if data.len() <= 8 {
        return false;
    }
    
    true
}

/// 压缩统计
#[derive(Debug, Clone)]
pub struct CompressionStats {
    pub original_size: usize,
    pub compressed_size: usize,
    pub ratio: f32,
    pub time_us: u64,
}

/// 带统计的压缩
pub fn compress_frame_with_stats(data: &[u8]) -> Result<(Vec<u8>, CompressionStats)> {
    let start = std::time::Instant::now();
    let compressed = compress_frame(data)?;
    let time_us = start.elapsed().as_micros() as u64;
    
    let stats = CompressionStats {
        original_size: data.len(),
        compressed_size: compressed.len(),
        ratio: if compressed.len() > 0 {
            data.len() as f32 / compressed.len() as f32
        } else {
            1.0
        },
        time_us,
    };
    
    Ok((compressed, stats))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compression_roundtrip() {
        let data = vec![0u8; 1024];
        let compressed = compress_frame(&data).unwrap();
        let decompressed = decompress_frame(&compressed).unwrap();
        assert_eq!(data, decompressed);
    }

    #[test]
    fn test_compression_ratio() {
        let mut data = Vec::with_capacity(10000);
        for i in 0..10000 {
            data.push((i % 256) as u8);
        }
        
        let (compressed, stats) = compress_frame_with_stats(&data).unwrap();
        assert!(stats.ratio > 1.0);
        assert!(compressed.len() < data.len());
        
        let decompressed = decompress_frame(&compressed).unwrap();
        assert_eq!(data, decompressed);
    }

    #[test]
    fn test_is_compressed() {
        let data = vec![0u8; 2048];
        assert!(!is_compressed(&data));
        
        let compressed = lz4_flex::compress_prepend_size(&data);
        assert!(is_compressed(&compressed));
        
        let decompressed = decompress_frame(&compressed).unwrap();
        assert_eq!(data, decompressed);
    }

    #[test]
    fn test_disabled_compression() {
        let config = CompressionConfig { enabled: false, level: 0 };
        let data = vec![1u8, 2, 3, 4, 5];
        let compressed = compress_frame_with_config(&data, &config).unwrap();
        assert_eq!(data, compressed);
    }
}
