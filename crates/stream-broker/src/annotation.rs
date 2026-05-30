//! 3D 空间手绘标注管理
//!
//! 支持专家在 VR 中通过手柄在 3D 空间画线，
//! 标注合并到点云流中，让所有参与者可见。

use std::collections::HashMap;
use std::sync::Arc;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use tracing::*;

use ply_parser::{PointCloudFrame, PointXYZRGB};
use crate::peer::PeerId;

/// 标注点 - 3D 空间中的一个点
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct AnnotationPoint {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub pressure: f32,
}

impl AnnotationPoint {
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z, pressure: 1.0 }
    }

    pub fn with_pressure(x: f32, y: f32, z: f32, pressure: f32) -> Self {
        Self { x, y, z, pressure }
    }
}

/// 标注线段 - 连续的点构成的画线
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnnotationStroke {
    pub id: String,
    pub points: Vec<AnnotationPoint>,
    pub color: (u8, u8, u8),
    pub width: f32,
    pub peer_id: String,
    pub display_name: String,
    pub created_at: f64,
    pub is_complete: bool,
}

impl AnnotationStroke {
    /// 创建新的线段
    pub fn new(peer_id: String, display_name: String, color: (u8, u8, u8)) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            points: Vec::new(),
            color,
            width: 0.005,
            peer_id,
            display_name,
            created_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs_f64(),
            is_complete: false,
        }
    }

    /// 添加点到线段
    pub fn add_point(&mut self, point: AnnotationPoint) {
        self.points.push(point);
    }

    /// 完成线段
    pub fn complete(&mut self) {
        self.is_complete = true;
    }

    /// 估算点数（用于生成点云）
    pub fn estimated_point_count(&self) -> usize {
        self.points.len() * 8
    }

    /// 转换为点云点（将细线转换为一串点）
    pub fn to_point_cloud_points(&self) -> Vec<PointXYZRGB> {
        let mut result = Vec::with_capacity(self.estimated_point_count());
        let (r, g, b) = self.color;

        for i in 0..self.points.len() {
            let p = &self.points[i];
            
            result.push(PointXYZRGB::new(p.x, p.y, p.z, r, g, b, 255));
            
            if i < self.points.len() - 1 {
                let next_p = &self.points[i + 1];
                let steps = 5;
                for step in 1..steps {
                    let t = step as f32 / steps as f32;
                    let x = p.x + (next_p.x - p.x) * t;
                    let y = p.y + (next_p.y - p.y) * t;
                    let z = p.z + (next_p.z - p.z) * t;
                    result.push(PointXYZRGB::new(x, y, z, r, g, b, 255));
                }
            }
        }

        result
    }
}

/// 标注会话管理器
#[derive(Clone)]
pub struct AnnotationManager {
    active_strokes: Arc<RwLock<HashMap<String, AnnotationStroke>>>,
    completed_strokes: Arc<RwLock<Vec<AnnotationStroke>>>,
    max_completed_strokes: usize,
}

impl AnnotationManager {
    /// 创建新的标注管理器
    pub fn new() -> Self {
        Self {
            active_strokes: Arc::new(RwLock::new(HashMap::new())),
            completed_strokes: Arc::new(RwLock::new(Vec::new())),
            max_completed_strokes: 100,
        }
    }

    /// 开始新的画线
    pub fn start_stroke(
        &self,
        peer_id: &PeerId,
        display_name: String,
        color: (u8, u8, u8),
        start_point: AnnotationPoint,
    ) -> String {
        let mut stroke = AnnotationStroke::new(peer_id.0.clone(), display_name, color);
        stroke.add_point(start_point);
        let stroke_id = stroke.id.clone();
        self.active_strokes.write().insert(stroke_id.clone(), stroke);
        trace!("Peer {} started stroke {}", peer_id, stroke_id);
        stroke_id
    }

    /// 向画线添加点
    pub fn add_to_stroke(&self, stroke_id: &str, point: AnnotationPoint) -> bool {
        if let Some(stroke) = self.active_strokes.write().get_mut(stroke_id) {
            stroke.add_point(point);
            true
        } else {
            false
        }
    }

    /// 完成画线
    pub fn complete_stroke(&self, stroke_id: &str) -> Option<AnnotationStroke> {
        let stroke = self.active_strokes.write().remove(stroke_id)?;
        
        let mut completed_strokes = self.completed_strokes.write();
        if completed_strokes.len() >= self.max_completed_strokes {
            completed_strokes.remove(0);
        }
        completed_strokes.push(stroke.clone());
        
        trace!("Stroke {} completed with {} points", stroke_id, stroke.points.len());
        Some(stroke)
    }

    /// 取消画线
    pub fn cancel_stroke(&self, stroke_id: &str) {
        self.active_strokes.write().remove(stroke_id);
    }

    /// 获取所有活动的画线（正在进行中）
    pub fn get_active_strokes(&self) -> Vec<AnnotationStroke> {
        self.active_strokes.read().values().cloned().collect()
    }

    /// 获取所有已完成的画线
    pub fn get_completed_strokes(&self) -> Vec<AnnotationStroke> {
        self.completed_strokes.read().clone()
    }

    /// 获取所有画线（活动 + 已完成）
    pub fn get_all_strokes(&self) -> Vec<AnnotationStroke> {
        let mut result = self.get_completed_strokes();
        result.extend(self.get_active_strokes());
        result
    }

    /// 清除所有标注
    pub fn clear_all(&self) {
        self.active_strokes.write().clear();
        self.completed_strokes.write().clear();
        info!("All annotations cleared");
    }

    /// 将标注合并到点云帧
    pub fn merge_into_frame(&self, frame: &PointCloudFrame) -> PointCloudFrame {
        let strokes = self.get_all_strokes();
        if strokes.is_empty() {
            return frame.clone();
        }

        let mut annotation_points = Vec::new();
        for stroke in &strokes {
            annotation_points.extend(stroke.to_point_cloud_points());
        }

        if annotation_points.is_empty() {
            return frame.clone();
        }

        let mut merged_points = frame.points.clone();
        merged_points.extend(annotation_points);

        let mut header = frame.header.clone();
        header.vertex_count = merged_points.len();

        PointCloudFrame {
            header,
            points: merged_points,
            timestamp: frame.timestamp,
            frame_number: frame.frame_number,
            compressed_size: None,
            checksum: frame.checksum,
        }
    }

    /// 获取所有标注的点数量
    pub fn total_annotation_points(&self) -> usize {
        self.get_all_strokes()
            .iter()
            .map(|s| s.estimated_point_count())
            .sum()
    }
}

impl Default for AnnotationManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_annotation_stroke() {
        let mut stroke = AnnotationStroke::new(
            "peer-1".to_string(),
            "Doctor A".to_string(),
            (255, 0, 0),
        );
        
        assert!(!stroke.is_complete);
        assert_eq!(stroke.points.len(), 0);
        
        stroke.add_point(AnnotationPoint::new(0.0, 0.0, 0.0));
        stroke.add_point(AnnotationPoint::new(0.1, 0.1, 0.1));
        stroke.add_point(AnnotationPoint::new(0.2, 0.2, 0.2));
        
        assert_eq!(stroke.points.len(), 3);
        
        let pc_points = stroke.to_point_cloud_points();
        assert!(!pc_points.is_empty());
        assert_eq!(pc_points[0].r, 255);
        assert_eq!(pc_points[0].g, 0);
        assert_eq!(pc_points[0].b, 0);
    }

    #[test]
    fn test_manager_start_complete() {
        let manager = AnnotationManager::new();
        let peer_id = PeerId("test-peer".to_string());
        
        let stroke_id = manager.start_stroke(
            &peer_id,
            "Test".to_string(),
            (0, 255, 0),
            AnnotationPoint::new(0.0, 0.0, 0.0),
        );
        
        assert_eq!(manager.get_active_strokes().len(), 1);
        assert_eq!(manager.get_completed_strokes().len(), 0);
        
        manager.add_to_stroke(&stroke_id, AnnotationPoint::new(0.1, 0.1, 0.1));
        manager.add_to_stroke(&stroke_id, AnnotationPoint::new(0.2, 0.2, 0.2));
        
        let completed = manager.complete_stroke(&stroke_id);
        assert!(completed.is_some());
        assert_eq!(completed.unwrap().points.len(), 3);
        
        assert_eq!(manager.get_active_strokes().len(), 0);
        assert_eq!(manager.get_completed_strokes().len(), 1);
    }

    #[test]
    fn test_merge_into_frame() {
        use ply_parser::{PlyHeader, PlyFormat, Property, PropertyType};
        
        let manager = AnnotationManager::new();
        let peer_id = PeerId("test-peer".to_string());
        
        let stroke_id = manager.start_stroke(
            &peer_id,
            "Test".to_string(),
            (255, 255, 0),
            AnnotationPoint::new(0.0, 0.0, 0.0),
        );
        manager.add_to_stroke(&stroke_id, AnnotationPoint::new(0.1, 0.1, 0.1));
        manager.complete_stroke(&stroke_id);
        
        let header = PlyHeader {
            format: PlyFormat::BinaryLittleEndian,
            version: "1.0".to_string(),
            vertex_count: 0,
            face_count: 0,
            vertex_properties: vec![
                Property::new("x", PropertyType::Float),
                Property::new("y", PropertyType::Float),
                Property::new("z", PropertyType::Float),
            ],
            face_properties: Vec::new(),
            comments: Vec::new(),
        };
        let frame = PointCloudFrame::new(header, Vec::new(), 0.0, 1);
        
        let merged = manager.merge_into_frame(&frame);
        assert!(merged.point_count() > 0);
    }
}
