//! 模拟深度相机阵列 - 生成测试用 PLY 点云流

use clap::Parser;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::UdpSocket;
use tokio::time;
use tracing::{info, debug, warn, Level};
use tracing_subscriber::FmtSubscriber;
use rand::Rng;
use anyhow::{anyhow, Result};

use ply_parser::{PlyHeader, PlyFormat, Property, PropertyType, PointXYZRGB};

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// 组播目标地址
    #[arg(long, default_value = "239.255.0.1:5000")]
    target_addr: SocketAddr,

    /// 网络接口 TTL
    #[arg(long, default_value_t = 64)]
    ttl: u32,

    /// 帧率 (fps)
    #[arg(long, default_value_t = 30)]
    fps: u32,

    /// 每帧点数
    #[arg(long, default_value_t = 50000)]
    points_per_frame: usize,

    /// 模拟手术场景类型
    #[arg(long, default_value = "surgery")]
    scene: String,

    /// 运行时长（秒），0 表示无限运行
    #[arg(long, default_value_t = 0)]
    duration: u64,

    /// 日志级别
    #[arg(long, default_value = "info")]
    log_level: String,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    let log_level = match args.log_level.to_lowercase().as_str() {
        "trace" => Level::TRACE,
        "debug" => Level::DEBUG,
        "info" => Level::INFO,
        "warn" => Level::WARN,
        "error" => Level::ERROR,
        _ => Level::INFO,
    };

    let subscriber = FmtSubscriber::builder()
        .with_max_level(log_level)
        .with_target(true)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    info!("Starting mock camera array...");
    info!("Target address: {}", args.target_addr);
    info!("FPS: {}", args.fps);
    info!("Points per frame: {}", args.points_per_frame);
    info!("Scene: {}", args.scene);

    if !args.target_addr.ip().is_multicast() {
        return Err(anyhow!("Target address {} is not a multicast address", args.target_addr.ip()));
    }

    let socket = UdpSocket::bind("0.0.0.0:0").await?;
    socket.set_multicast_ttl_v4(args.ttl)?;
    
    info!("UDP socket bound to {}", socket.local_addr()?);

    let frame_interval = Duration::from_micros(1_000_000 / args.fps as u64);
    let mut frame_number: u32 = 0;
    let start_time = std::time::Instant::now();

    let mut scene_generator = SceneGenerator::new(&args.scene, args.points_per_frame);

    loop {
        if args.duration > 0 && start_time.elapsed().as_secs() >= args.duration {
            info!("Duration reached, stopping...");
            break;
        }

        let frame_start = std::time::Instant::now();
        
        let ply_data = scene_generator.generate_frame(frame_number);
        
        match socket.send_to(&ply_data, args.target_addr).await {
            Ok(len) => {
                debug!(
                    "Sent frame #{}: {} bytes, {} points",
                    frame_number,
                    len,
                    args.points_per_frame
                );
            }
            Err(e) => {
                warn!("Failed to send frame #{}: {}", frame_number, e);
            }
        }

        frame_number += 1;

        let elapsed = frame_start.elapsed();
        if elapsed < frame_interval {
            time::sleep(frame_interval - elapsed).await;
        } else {
            warn!(
                "Frame #{} took {:?}, exceeding interval {:?}",
                frame_number - 1,
                elapsed,
                frame_interval
            );
        }
    }

    info!("Mock camera stopped. Sent {} frames", frame_number);
    Ok(())
}

/// 场景生成器 - 生成不同类型的模拟手术场景
struct SceneGenerator {
    scene_type: String,
    points_per_frame: usize,
    rng: rand::rngs::StdRng,
    time: f64,
    header_template: Vec<u8>,
}

impl SceneGenerator {
    fn new(scene_type: &str, points_per_frame: usize) -> Self {
        let rng = rand::SeedableRng::seed_from_u64(42);
        
        let header_template = Self::create_ply_header(points_per_frame);
        
        Self {
            scene_type: scene_type.to_string(),
            points_per_frame,
            rng,
            time: 0.0,
            header_template,
        }
    }

    fn create_ply_header(points_per_frame: usize) -> Vec<u8> {
        let header_str = format!(
            "ply\nformat binary_little_endian 1.0\ncomment SurgiXR Mock Camera\nelement vertex {}\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nproperty uchar alpha\nend_header\n",
            points_per_frame
        );
        header_str.into_bytes()
    }

    fn generate_frame(&mut self, frame_number: u32) -> Vec<u8> {
        let mut data = Vec::with_capacity(
            self.header_template.len() + self.points_per_frame * std::mem::size_of::<PointXYZRGB>()
        );
        
        data.extend_from_slice(&self.header_template);
        
        self.time = frame_number as f64 / 30.0;
        
        let points = match self.scene_type.as_str() {
            "surgery" => self.generate_surgery_scene(),
            "operating_room" => self.generate_operating_room(),
            "anatomy" => self.generate_anatomy_model(),
            _ => self.generate_surgery_scene(),
        };
        
        for point in points {
            data.extend_from_slice(point.as_bytes());
        }
        
        self.time += 1.0 / 30.0;
        data
    }

    /// 生成手术场景 - 包含手术台、医生、患者
    fn generate_surgery_scene(&mut self) -> Vec<PointXYZRGB> {
        let mut points = Vec::with_capacity(self.points_per_frame);
        let t = self.time;
        
        for i in 0..self.points_per_frame {
            let ratio = i as f32 / self.points_per_frame as f32;
            
            let (x, y, z, r, g, b) = if ratio < 0.4 {
                self.generate_surgical_table(ratio)
            } else if ratio < 0.6 {
                self.generate_patient_body(ratio, t)
            } else if ratio < 0.8 {
                self.generate_surgeon_hands(ratio, t)
            } else {
                self.generate_room_background(ratio)
            };
            
            points.push(PointXYZRGB::new(x, y, z, r, g, b, 255));
        }
        
        points
    }

    /// 生成手术台
    fn generate_surgical_table(&mut self, ratio: f32) -> (f32, f32, f32, u8, u8, u8) {
        let x = (ratio - 0.2) * 4.0;
        let y = 0.8 + self.rng.gen_range(-0.01..0.01);
        let z = (self.rng.gen::<f32>() - 0.5) * 1.5;
        
        let metalness = self.rng.gen_range(0.8..1.0);
        let r = (180.0 * metalness) as u8;
        let g = (180.0 * metalness) as u8;
        let b = (190.0 * metalness) as u8;
        
        (x, y, z, r, g, b)
    }

    /// 生成患者身体
    fn generate_patient_body(&mut self, ratio: f32, t: f64) -> (f32, f32, f32, u8, u8, u8) {
        let x = (ratio - 0.5) * 2.0 + (t.sin() as f32) * 0.002;
        let y = 0.85 + self.rng.gen_range(0.0..0.15);
        let z = (self.rng.gen::<f32>() - 0.5) * 0.8;
        
        let dist_from_center = (x * x + z * z).sqrt();
        let skin_tone = if dist_from_center < 0.3 {
            (255u8, 200u8, 170u8)
        } else {
            (200u8, 180u8, 170u8)
        };
        
        let breathing_offset = (t * 0.5).sin() as f32 * 0.01;
        
        (x, y + breathing_offset, z, skin_tone.0, skin_tone.1, skin_tone.2)
    }

    /// 生成医生手部（带动态运动）
    fn generate_surgeon_hands(&mut self, ratio: f32, t: f64) -> (f32, f32, f32, u8, u8, u8) {
        let hand_side = if ratio < 0.7 { 0.0 } else { 1.0 };
        
        let base_x = -0.3 + hand_side * 0.6;
        let base_y = 1.0 + (t * 2.0).sin() as f32 * 0.05;
        let base_z = -0.2 + hand_side * 0.4;
        
        let x = base_x + self.rng.gen_range(-0.1..0.1);
        let y = base_y + self.rng.gen_range(-0.05..0.05);
        let z = base_z + self.rng.gen_range(-0.05..0.05);
        
        let is_instrument = self.rng.gen::<f32>() < 0.3;
        let (r, g, b) = if is_instrument {
            (200u8, 200u8, 220u8)
        } else {
            (255u8, 210u8, 180u8)
        };
        
        (x, y, z, r, g, b)
    }

    /// 生成手术室背景
    fn generate_room_background(&mut self, ratio: f32) -> (f32, f32, f32, u8, u8, u8) {
        let x = (self.rng.gen::<f32>() - 0.5) * 5.0;
        let y = self.rng.gen::<f32>() * 3.0;
        let z = (self.rng.gen::<f32>() - 0.5) * 5.0;
        
        let dist = (x * x + y * y + z * z).sqrt();
        let fog_factor = (dist / 5.0).min(1.0);
        
        let base_r = 100u8;
        let base_g = 100u8;
        let base_b = 120u8;
        
        let r = (base_r as f32 * (1.0 - fog_factor * 0.5)) as u8;
        let g = (base_g as f32 * (1.0 - fog_factor * 0.5)) as u8;
        let b = (base_b as f32 * (1.0 - fog_factor * 0.3)) as u8;
        
        (x, y, z, r, g, b)
    }

    /// 生成完整手术室场景
    fn generate_operating_room(&mut self) -> Vec<PointXYZRGB> {
        let mut points = Vec::with_capacity(self.points_per_frame);
        
        for _ in 0..self.points_per_frame {
            let obj_type = self.rng.gen_range(0..100);
            
            let (x, y, z, r, g, b) = match obj_type {
                0..=30 => self.generate_floor(),
                31..=40 => self.generate_walls(),
                41..=50 => self.generate_medical_equipment(),
                51..=70 => self.generate_surgical_lights(),
                _ => self.generate_monitors(),
            };
            
            points.push(PointXYZRGB::new(x, y, z, r, g, b, 255));
        }
        
        points
    }

    fn generate_floor(&mut self) -> (f32, f32, f32, u8, u8, u8) {
        let x = (self.rng.gen::<f32>() - 0.5) * 6.0;
        let y = 0.0;
        let z = (self.rng.gen::<f32>() - 0.5) * 6.0;
        
        let pattern = ((x * 2.0).sin() * (z * 2.0).sin()) > 0.0;
        let (r, g, b) = if pattern {
            (80u8, 80u8, 90u8)
        } else {
            (70u8, 70u8, 80u8)
        };
        
        (x, y, z, r, g, b)
    }

    fn generate_walls(&mut self) -> (f32, f32, f32, u8, u8, u8) {
        let wall = self.rng.gen_range(0..4);
        let (x, y, z) = match wall {
            0 => (-3.0, self.rng.gen::<f32>() * 4.0, (self.rng.gen::<f32>() - 0.5) * 6.0),
            1 => (3.0, self.rng.gen::<f32>() * 4.0, (self.rng.gen::<f32>() - 0.5) * 6.0),
            2 => ((self.rng.gen::<f32>() - 0.5) * 6.0, self.rng.gen::<f32>() * 4.0, -3.0),
            _ => ((self.rng.gen::<f32>() - 0.5) * 6.0, self.rng.gen::<f32>() * 4.0, 3.0),
        };
        
        (x, y, z, 240, 240, 245)
    }

    fn generate_medical_equipment(&mut self) -> (f32, f32, f32, u8, u8, u8) {
        let x = self.rng.gen_range(-2.5..2.5);
        let y = self.rng.gen_range(0.5..2.0);
        let z = self.rng.gen_range(-2.5..2.5);
        
        let r = self.rng.gen_range(200..230);
        let g = self.rng.gen_range(200..230);
        let b = self.rng.gen_range(210..240);
        
        (x, y, z, r as u8, g as u8, b as u8)
    }

    fn generate_surgical_lights(&mut self) -> (f32, f32, f32, u8, u8, u8) {
        let x = (self.rng.gen::<f32>() - 0.5) * 1.0;
        let y = 2.8 + self.rng.gen_range(-0.1..0.1);
        let z = (self.rng.gen::<f32>() - 0.5) * 1.0;
        
        let intensity = self.rng.gen_range(0.8..1.0);
        let r = (255.0 * intensity) as u8;
        let g = (250.0 * intensity) as u8;
        let b = (230.0 * intensity) as u8;
        
        (x, y, z, r, g, b)
    }

    fn generate_monitors(&mut self) -> (f32, f32, f32, u8, u8, u8) {
        let x = self.rng.gen_range(-2.5..2.5);
        let y = self.rng.gen_range(1.5..2.5);
        let z = -2.8 + self.rng.gen_range(-0.1..0.1);
        
        let is_on = self.rng.gen::<f32>() < 0.8;
        let (r, g, b) = if is_on {
            let screen_type = self.rng.gen_range(0..3);
            match screen_type {
                0 => (0, 200, 150),
                1 => (255, 100, 100),
                _ => (100, 150, 255),
            }
        } else {
            (30, 30, 40)
        };
        
        (x, y, z, r, g, b)
    }

    /// 生成解剖模型
    fn generate_anatomy_model(&mut self) -> Vec<PointXYZRGB> {
        let mut points = Vec::with_capacity(self.points_per_frame);
        let t = self.time;
        
        for i in 0..self.points_per_frame {
            let theta = (i as f32 / self.points_per_frame as f32) * std::f32::consts::PI * 2.0;
            let phi = (self.rng.gen::<f32>() - 0.5) * std::f32::consts::PI;
            
            let r = 0.3 + self.rng.gen_range(-0.02..0.02);
            let heartbeat = 1.0 + (t * 1.2).sin() as f32 * 0.02;
            
            let x = r * heartbeat * theta.cos() * phi.cos();
            let y = 0.9 + r * heartbeat * phi.sin();
            let z = r * heartbeat * theta.sin() * phi.cos();
            
            let oxygenation = self.rng.gen_range(0.85..0.95);
            let r_color = if oxygenation > 0.9 {
                (180u8, 20u8, 30u8)
            } else {
                (150u8, 30u8, 40u8)
            };
            
            points.push(PointXYZRGB::new(x, y, z, r_color.0, r_color.1, r_color.2, 255));
        }
        
        points
    }
}
