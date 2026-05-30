use crate::error::*;
use crate::point::*;
use serde::{Deserialize, Serialize};

/// PLY 文件格式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlyFormat {
    Ascii,
    BinaryLittleEndian,
    BinaryBigEndian,
}

impl PlyFormat {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "ascii" => Some(PlyFormat::Ascii),
            "binary_little_endian" => Some(PlyFormat::BinaryLittleEndian),
            "binary_big_endian" => Some(PlyFormat::BinaryBigEndian),
            _ => None,
        }
    }
}

/// PLY 文件头
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlyHeader {
    pub format: PlyFormat,
    pub version: String,
    pub vertex_count: usize,
    pub face_count: usize,
    pub vertex_properties: Vec<Property>,
    pub face_properties: Vec<Property>,
    pub comments: Vec<String>,
}

impl PlyHeader {
    /// 解析 PLY 头部，返回头部和头部大小（字节）
    pub fn parse(data: &[u8]) -> Result<(Self, usize)> {
        use nom::{
            bytes::complete::{tag, take_while},
            character::complete::{digit1, space1, line_ending, not_line_ending},
            IResult,
        };

        fn parse_header(input: &[u8]) -> IResult<&[u8], (PlyHeader, usize)> {
            let start = input;
            
            let (input, _) = tag("ply")(input)?;
            let (input, _) = line_ending(input)?;
            
            let (input, _) = tag("format")(input)?;
            let (input, _) = space1(input)?;
            let (input, format_str) = take_while(|c: u8| !c.is_ascii_whitespace())(input)?;
            let (input, _) = space1(input)?;
            let (input, version) = take_while(|c: u8| !c.is_ascii_whitespace())(input)?;
            let (input, _) = line_ending(input)?;
            
            let format = PlyFormat::from_str(std::str::from_utf8(format_str).unwrap())
                .ok_or_else(|| nom::Err::Error(nom::error::Error::new(input, nom::error::ErrorKind::Tag)))?;
            
            let mut header = PlyHeader {
                format,
                version: std::str::from_utf8(version).unwrap().to_string(),
                vertex_count: 0,
                face_count: 0,
                vertex_properties: Vec::new(),
                face_properties: Vec::new(),
                comments: Vec::new(),
            };

            let mut input = input;
            loop {
                if input.starts_with(b"end_header") {
                    let (rest, _) = tag("end_header")(input)?;
                    let (rest, _) = line_ending(rest)?;
                    let header_size = start.len() - rest.len();
                    return Ok((rest, (header, header_size)));
                }
                
                if input.starts_with(b"comment") {
                    let (rest, _) = tag("comment")(input)?;
                    let (rest, _) = space1(rest)?;
                    let (rest, comment) = not_line_ending(rest)?;
                    let (rest, _) = line_ending(rest)?;
                    header.comments.push(std::str::from_utf8(comment).unwrap().to_string());
                    input = rest;
                    continue;
                }
                
                if input.starts_with(b"element") {
                    let (rest, _) = tag("element")(input)?;
                    let (rest, _) = space1(rest)?;
                    let (rest, element_name) = take_while(|c: u8| !c.is_ascii_whitespace())(rest)?;
                    let (rest, _) = space1(rest)?;
                    let (rest, count_str) = digit1(rest)?;
                    let (rest, _) = line_ending(rest)?;
                    
                    let count = std::str::from_utf8(count_str).unwrap().parse::<usize>().unwrap();
                    let element_name_str = std::str::from_utf8(element_name).unwrap();
                    
                    let mut rest = rest;
                    let mut properties = Vec::new();
                    
                    while rest.starts_with(b"property") {
                        let (r, _) = tag("property")(rest)?;
                        let (r, _) = space1(r)?;
                        let (r, type_str) = take_while(|c: u8| !c.is_ascii_whitespace())(r)?;
                        let (r, _) = space1(r)?;
                        let (r, prop_name) = take_while(|c: u8| !c.is_ascii_whitespace())(r)?;
                        let (r, _) = line_ending(r)?;
                        
                        let data_type = PropertyType::from_str(std::str::from_utf8(type_str).unwrap())
                            .ok_or_else(|| nom::Err::Error(nom::error::Error::new(r, nom::error::ErrorKind::Tag)))?;
                        
                        properties.push(Property::new(
                            std::str::from_utf8(prop_name).unwrap(),
                            data_type,
                        ));
                        rest = r;
                    }
                    
                    match element_name_str {
                        "vertex" => {
                            header.vertex_count = count;
                            header.vertex_properties = properties;
                        }
                        "face" => {
                            header.face_count = count;
                            header.face_properties = properties;
                        }
                        _ => {}
                    }
                    
                    input = rest;
                    continue;
                }
                
                let (rest, _) = not_line_ending(input)?;
                let (rest, _) = line_ending(rest)?;
                input = rest;
            }
        }

        match parse_header(data) {
            Ok((_, (header, size))) => Ok((header, size)),
            Err(e) => Err(ParserError::from(e)),
        }
    }

    /// 计算每个点的字节跨度
    pub fn calculate_point_stride(&self) -> usize {
        self.vertex_properties.iter()
            .map(|p| p.data_type.size())
            .sum()
    }

    /// 检查是否包含必要的属性（x, y, z, red, green, blue）
    pub fn has_required_properties(&self) -> bool {
        let required = ["x", "y", "z", "red", "green", "blue"];
        required.iter().all(|&name| {
            self.vertex_properties.iter().any(|p| p.name == name)
        })
    }

    /// 获取属性的字节偏移
    pub fn get_property_offset(&self, name: &str) -> Option<usize> {
        let mut offset = 0;
        for prop in &self.vertex_properties {
            if prop.name == name {
                return Some(offset);
            }
            offset += prop.data_type.size();
        }
        None
    }
}
