//! 高性能 PLY 点云格式解析库
//!
//! 支持二进制 PLY 格式的零拷贝解析，针对点云数据优化。
//! 支持 LZ4 压缩的帧数据。

mod error;
mod header;
mod parser;
mod point;
mod frame;
pub mod compression;

pub use error::*;
pub use header::*;
pub use parser::*;
pub use point::*;
pub use frame::*;
pub use compression::*;

use bytes::Bytes;

/// PLY 格式解析器
#[derive(Debug, Clone)]
pub struct PlyParser {
    header: PlyHeader,
    point_offset: usize,
    point_stride: usize,
}

impl PlyParser {
    /// 从字节数据创建解析器
    pub fn new(data: &[u8]) -> Result<Self> {
        let (header, header_size) = PlyHeader::parse(data)?;
        let point_stride = header.calculate_point_stride();
        
        Ok(Self {
            header,
            point_offset: header_size,
            point_stride,
        })
    }

    /// 解析所有点（零拷贝，返回引用切片）
    pub fn parse_points<'a>(&self, data: &'a [u8]) -> Result<&'a [PointXYZRGB]> {
        if self.header.format != PlyFormat::BinaryLittleEndian {
            return Err(ParserError::UnsupportedFormat(
                "Only binary little-endian PLY is supported".into()
            ));
        }

        let points_data = &data[self.point_offset..];
        let point_count = self.header.vertex_count;
        let expected_size = point_count * self.point_stride;

        if points_data.len() < expected_size {
            return Err(ParserError::IncompleteData {
                expected: expected_size,
                actual: points_data.len(),
            });
        }

        if self.point_stride == std::mem::size_of::<PointXYZRGB>() {
            let (prefix, points, suffix) = unsafe {
                points_data.align_to::<PointXYZRGB>()
            };
            
            if !prefix.is_empty() || !suffix.is_empty() || points.len() != point_count {
                return Err(ParserError::AlignmentError);
            }
            
            Ok(points)
        } else {
            Err(ParserError::UnsupportedStride {
                expected: std::mem::size_of::<PointXYZRGB>(),
                actual: self.point_stride,
            })
        }
    }

    /// 解析完整帧，包含元数据
    pub fn parse_frame(&self, data: Bytes, frame_number: u32, timestamp: f64) -> Result<PointCloudFrame> {
        let points = self.parse_points(&data)?.to_vec();
        
        Ok(PointCloudFrame {
            header: self.header.clone(),
            points,
            timestamp,
            frame_number,
            compressed_size: None,
            checksum: calculate_checksum(&data),
        })
    }

    /// 获取头部信息
    pub fn header(&self) -> &PlyHeader {
        &self.header
    }

    /// 获取点数量
    pub fn point_count(&self) -> usize {
        self.header.vertex_count
    }

    /// 检查数据是否包含完整的帧
    pub fn is_complete(&self, data: &[u8]) -> bool {
        data.len() >= self.point_offset + self.header.vertex_count * self.point_stride
    }
}

/// 计算数据的校验和
fn calculate_checksum(data: &[u8]) -> u32 {
    let mut checksum: u32 = 0;
    for chunk in data.chunks(4) {
        let mut val: u32 = 0;
        for (i, &b) in chunk.iter().enumerate() {
            val |= (b as u32) << (i * 8);
        }
        checksum = checksum.wrapping_add(val);
    }
    checksum
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_ply() -> Vec<u8> {
        let header = b"ply\nformat binary_little_endian 1.0\nelement vertex 2\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nproperty uchar alpha\nend_header\n";
        
        let mut data = header.to_vec();
        
        let points = [
            PointXYZRGB { x: 1.0, y: 2.0, z: 3.0, r: 255, g: 0, b: 0, a: 255 },
            PointXYZRGB { x: 4.0, y: 5.0, z: 6.0, r: 0, g: 255, b: 0, a: 255 },
        ];
        
        for point in &points {
            unsafe {
                let bytes = std::slice::from_raw_parts(
                    point as *const PointXYZRGB as *const u8,
                    std::mem::size_of::<PointXYZRGB>(),
                );
                data.extend_from_slice(bytes);
            }
        }
        
        data
    }

    #[test]
    fn test_parse_header() {
        let data = create_test_ply();
        let parser = PlyParser::new(&data).unwrap();
        assert_eq!(parser.point_count(), 2);
        assert_eq!(parser.header().format, PlyFormat::BinaryLittleEndian);
    }

    #[test]
    fn test_parse_points() {
        let data = create_test_ply();
        let parser = PlyParser::new(&data).unwrap();
        let points = parser.parse_points(&data).unwrap();
        
        assert_eq!(points.len(), 2);
        
        unsafe {
            let p0 = std::ptr::addr_of!(points[0].x).read_unaligned();
            let r0 = std::ptr::addr_of!(points[0].r).read_unaligned();
            let p1_z = std::ptr::addr_of!(points[1].z).read_unaligned();
            let g1 = std::ptr::addr_of!(points[1].g).read_unaligned();
            
            assert_eq!(p0, 1.0);
            assert_eq!(r0, 255);
            assert_eq!(p1_z, 6.0);
            assert_eq!(g1, 255);
        }
    }

    #[test]
    fn test_compression_roundtrip() {
        let data = create_test_ply();
        let compressed = compress_frame(&data).unwrap();
        let decompressed = decompress_frame(&compressed).unwrap();
        assert_eq!(data, decompressed);
    }
}
