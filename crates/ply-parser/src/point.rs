use serde::{Deserialize, Serialize};

/// 3D 点云数据点 - XYZ 坐标 + RGBA 颜色
/// 
/// 内存布局与 PLY 二进制格式完全一致，支持零拷贝解析
#[repr(C, packed)]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PointXYZRGB {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl PointXYZRGB {
    /// 创建新的点
    pub fn new(x: f32, y: f32, z: f32, r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { x, y, z, r, g, b, a }
    }

    /// 计算到另一个点的欧氏距离
    pub fn distance(&self, other: &Self) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    /// 转换为字节切片（零拷贝）
    pub fn as_bytes(&self) -> &[u8] {
        unsafe {
            std::slice::from_raw_parts(
                self as *const Self as *const u8,
                std::mem::size_of::<Self>(),
            )
        }
    }

    /// 从字节切片转换（零拷贝）
    pub fn from_bytes(bytes: &[u8]) -> Option<&Self> {
        if bytes.len() != std::mem::size_of::<Self>() {
            return None;
        }
        unsafe {
            Some(&*(bytes.as_ptr() as *const Self))
        }
    }
}

impl Default for PointXYZRGB {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        }
    }
}

/// PLY 属性类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PropertyType {
    Char,
    UChar,
    Short,
    UShort,
    Int,
    UInt,
    Float,
    Double,
}

impl PropertyType {
    /// 获取类型大小（字节）
    pub fn size(&self) -> usize {
        match self {
            PropertyType::Char | PropertyType::UChar => 1,
            PropertyType::Short | PropertyType::UShort => 2,
            PropertyType::Int | PropertyType::UInt | PropertyType::Float => 4,
            PropertyType::Double => 8,
        }
    }

    /// 从字符串解析类型
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "char" | "int8" => Some(PropertyType::Char),
            "uchar" | "uint8" => Some(PropertyType::UChar),
            "short" | "int16" => Some(PropertyType::Short),
            "ushort" | "uint16" => Some(PropertyType::UShort),
            "int" | "int32" => Some(PropertyType::Int),
            "uint" | "uint32" => Some(PropertyType::UInt),
            "float" | "float32" => Some(PropertyType::Float),
            "double" | "float64" => Some(PropertyType::Double),
            _ => None,
        }
    }
}

/// PLY 属性定义
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Property {
    pub name: String,
    pub data_type: PropertyType,
}

impl Property {
    pub fn new(name: &str, data_type: PropertyType) -> Self {
        Self {
            name: name.to_string(),
            data_type,
        }
    }
}
