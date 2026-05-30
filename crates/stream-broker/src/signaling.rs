//! WebRTC 信令服务器 - WebSocket 实现

use std::collections::HashMap;
use std::sync::Arc;
use parking_lot::RwLock;
use warp::{ws::{WebSocket, Message}, Filter, Rejection, Reply};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tracing::*;
use anyhow::Result;
use futures::{StreamExt, SinkExt};

use crate::{StreamBroker, Peer, PeerRole};
use crate::types::SessionId;
use crate::peer::PeerId;
use crate::config::PeerConfig;
use crate::webrtc_handler::WebRtcHandler;
use crate::annotation::{AnnotationPoint, AnnotationStroke};

/// 信令消息类型
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SignalingMessage {
    /// 加入会话请求
    Join {
        session_id: String,
        role: String,
        display_name: String,
        password: Option<String>,
    },
    /// 加入响应
    JoinResponse {
        success: bool,
        peer_id: Option<String>,
        session_id: Option<String>,
        error: Option<String>,
    },
    /// SDP Offer
    Offer {
        peer_id: String,
        session_id: String,
        sdp: String,
        sdp_type: String,
    },
    /// SDP Answer
    Answer {
        peer_id: String,
        session_id: String,
        sdp: String,
        sdp_type: String,
    },
    /// ICE 候选
    IceCandidate {
        peer_id: String,
        session_id: String,
        candidate: String,
        sdp_mid: Option<String>,
        sdp_mline_index: Option<u16>,
    },
    /// 配置更新
    ConfigUpdate {
        quality: String,
        max_fps: Option<u32>,
    },
    /// 会话列表请求
    ListSessions,
    /// 会话列表响应
    SessionsList {
        sessions: Vec<crate::types::SessionInfo>,
    },
    /// 错误消息
    Error {
        message: String,
    },
    /// 心跳
    Ping,
    /// 心跳响应
    Pong,
    /// 开始标注画线
    AnnotationStart {
        stroke_id: String,
        x: f32,
        y: f32,
        z: f32,
        color: [u8; 3],
        pressure: f32,
    },
    /// 添加标注点
    AnnotationPoint {
        stroke_id: String,
        x: f32,
        y: f32,
        z: f32,
        pressure: f32,
    },
    /// 完成标注画线
    AnnotationEnd {
        stroke_id: String,
    },
    /// 取消标注画线
    AnnotationCancel {
        stroke_id: String,
    },
    /// 清除所有标注
    AnnotationClear,
    /// 标注同步（发送给新连接的 peer）
    AnnotationSync {
        strokes: Vec<AnnotationStroke>,
    },
    /// 标注广播（通知其他 peer）
    AnnotationBroadcast {
        stroke: AnnotationStroke,
    },
}

/// 信令服务器
pub struct SignalingServer {
    broker: StreamBroker,
    addr: std::net::SocketAddr,
    connections: Arc<RwLock<HashMap<PeerId, mpsc::Sender<SignalingMessage>>>>,
}

impl SignalingServer {
    /// 创建新的信令服务器
    pub fn new(broker: StreamBroker, addr: std::net::SocketAddr) -> Self {
        Self {
            broker,
            addr,
            connections: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// 运行信令服务器
    pub async fn run(self) -> Result<()> {
        info!("Starting signaling server on {}", self.addr);

        let broker = self.broker.clone();
        let connections = self.connections.clone();

        let ws_route = warp::path("ws")
            .and(warp::ws())
            .and(warp::any().map(move || broker.clone()))
            .and(warp::any().map(move || connections.clone()))
            .map(|ws: warp::ws::Ws, broker, connections| {
                ws.on_upgrade(move |socket| handle_connection(socket, broker, connections))
            });

        let sessions_route = warp::path("api")
            .and(warp::path("sessions"))
            .and(warp::get())
            .and(warp::any().map(move || self.broker.clone()))
            .and_then(handle_sessions_list);

        let health_route = warp::path("health")
            .map(|| warp::reply::json(&serde_json::json!({"status": "ok"})));

        let cors = warp::cors()
            .allow_any_origin()
            .allow_headers(vec!["Content-Type", "Authorization"])
            .allow_methods(vec!["GET", "POST", "OPTIONS"]);

        let routes = ws_route
            .or(sessions_route)
            .or(health_route)
            .with(cors)
            .with(warp::trace::request());

        warp::serve(routes).run(self.addr).await;

        Ok(())
    }

    /// 发送消息给指定对等方
    pub fn send_to_peer(&self, peer_id: &PeerId, message: SignalingMessage) -> Result<()> {
        if let Some(tx) = self.connections.read().get(peer_id) {
            let tx = tx.clone();
            tokio::spawn(async move {
                let _ = tx.send(message).await;
            });
        }
        Ok(())
    }
}

/// 处理会话列表 API
async fn handle_sessions_list(broker: StreamBroker) -> Result<impl Reply, Rejection> {
    let sessions: Vec<_> = broker.get_all_sessions()
        .iter()
        .map(|s| s.info())
        .collect();
    
    Ok(warp::reply::json(&serde_json::json!({ "sessions": sessions })))
}

/// 处理 WebSocket 连接
async fn handle_connection(
    ws: WebSocket,
    broker: StreamBroker,
    connections: Arc<RwLock<HashMap<PeerId, mpsc::Sender<SignalingMessage>>>>,
) {
    let (mut ws_tx, mut ws_rx) = ws.split();
    let (tx, mut rx) = mpsc::channel::<SignalingMessage>(128);
    
    let mut peer_id: Option<PeerId> = None;
    let mut session_id: Option<SessionId> = None;

    info!("New WebSocket connection established");

    loop {
        tokio::select! {
            Some(msg) = ws_rx.next() => {
                match msg {
                    Ok(msg) if msg.is_text() => {
                        let text = msg.to_str().unwrap_or("");
                        match serde_json::from_str::<SignalingMessage>(text) {
                            Ok(message) => {
                                let result = handle_signaling_message(
                                    message,
                                    &broker,
                                    &mut peer_id,
                                    &mut session_id,
                                    &tx,
                                    &connections,
                                ).await;
                                
                                match result {
                                    Ok(Some(response)) => {
                                        if let Ok(json) = serde_json::to_string(&response) {
                                            let _ = ws_tx.send(Message::text(json)).await;
                                        }
                                    }
                                    Ok(None) => {}
                                    Err(e) => {
                                        error!("Error handling signaling message: {}", e);
                                        let error_msg = SignalingMessage::Error {
                                            message: e.to_string(),
                                        };
                                        if let Ok(json) = serde_json::to_string(&error_msg) {
                                            let _ = ws_tx.send(Message::text(json)).await;
                                        }
                                    }
                                }
                            }
                            Err(e) => {
                                warn!("Invalid JSON message: {}", e);
                            }
                        }
                    }
                    Ok(msg) if msg.is_binary() => {
                        warn!("Unexpected binary message");
                    }
                    Ok(msg) if msg.is_close() => {
                        info!("WebSocket connection closed");
                        break;
                    }
                    Ok(msg) if msg.is_ping() => {
                        let _ = ws_tx.send(Message::pong(Vec::new())).await;
                    }
                    Ok(msg) if msg.is_pong() => {}
                    Ok(_) => {}
                    Err(e) => {
                        error!("WebSocket error: {}", e);
                        break;
                    }
                }
            }
            Some(msg) = rx.recv() => {
                if let Ok(json) = serde_json::to_string(&msg) {
                    if let Err(e) = ws_tx.send(Message::text(json)).await {
                        error!("Failed to send message: {}", e);
                        break;
                    }
                }
            }
            else => {
                break;
            }
        }
    }

    if let Some(pid) = &peer_id {
        connections.write().remove(pid);
        broker.remove_peer(pid);
        
        if let Some(sid) = &session_id {
            if let Some(session) = broker.get_session(sid) {
                session.remove_peer(pid);
            }
        }
        
        info!("Peer {} disconnected", pid);
    }
}

/// 处理信令消息
async fn handle_signaling_message(
    message: SignalingMessage,
    broker: &StreamBroker,
    peer_id: &mut Option<PeerId>,
    session_id: &mut Option<SessionId>,
    tx: &mpsc::Sender<SignalingMessage>,
    connections: &Arc<RwLock<HashMap<PeerId, mpsc::Sender<SignalingMessage>>>>,
) -> Result<Option<SignalingMessage>> {
    match message {
        SignalingMessage::Ping => {
            Ok(Some(SignalingMessage::Pong))
        }

        SignalingMessage::ListSessions => {
            let sessions: Vec<_> = broker.get_all_sessions()
                .iter()
                .map(|s| s.info())
                .collect();
            Ok(Some(SignalingMessage::SessionsList { sessions }))
        }

        SignalingMessage::Join { session_id: sid, role, display_name, password: _ } => {
            let parsed_session_id = SessionId(sid.clone());
            
            let peer_role = match role.parse::<PeerRole>() {
                Ok(r) => r,
                Err(e) => return Ok(Some(SignalingMessage::JoinResponse {
                    success: false,
                    peer_id: None,
                    session_id: None,
                    error: Some(format!("Invalid role: {}", e)),
                })),
            };

            let Some(session) = broker.get_session(&parsed_session_id) else {
                return Ok(Some(SignalingMessage::JoinResponse {
                    success: false,
                    peer_id: None,
                    session_id: None,
                    error: Some("Session not found".to_string()),
                }));
            };

            let peer = Peer::new(peer_role, display_name, PeerConfig::default());
            let pid = peer.id().clone();
            let display_name = peer.display_name().to_string();
            
            broker.add_peer(peer.clone());
            session.add_peer(Arc::new(peer));
            
            connections.write().insert(pid.clone(), tx.clone());
            
            *peer_id = Some(pid.clone());
            *session_id = Some(parsed_session_id.clone());

            info!(
                "Peer {} ({}) joined session {} as {}",
                pid,
                display_name,
                parsed_session_id,
                peer_role
            );

            Ok(Some(SignalingMessage::JoinResponse {
                success: true,
                peer_id: Some(pid.0),
                session_id: Some(parsed_session_id.0),
                error: None,
            }))
        }

        SignalingMessage::Offer { peer_id: pid, session_id: sid, sdp, sdp_type } => {
            let parsed_peer_id = PeerId(pid);
            let parsed_session_id = SessionId(sid);
            
            if let Some(peer) = broker.get_peer(&parsed_peer_id) {
                let webrtc = WebRtcHandler::new(peer.role()).await?;
                webrtc.set_remote_offer(&sdp, &sdp_type).await?;
                peer.set_webrtc_handler(webrtc).await;
                
                if let Some(session) = broker.get_session(&parsed_session_id) {
                    session.add_peer(peer.clone());
                }
                
                let answer = peer.webrtc().lock().await.as_ref()
                    .unwrap()
                    .create_answer()
                    .await?;
                
                return Ok(Some(SignalingMessage::Answer {
                    peer_id: parsed_peer_id.0,
                    session_id: parsed_session_id.0,
                    sdp: answer.0,
                    sdp_type: answer.1,
                }));
            }
            
            Ok(Some(SignalingMessage::Error {
                message: "Peer not found".to_string(),
            }))
        }

        SignalingMessage::Answer { peer_id: pid, sdp, sdp_type, .. } => {
            let parsed_peer_id = PeerId(pid);
            
            if let Some(peer) = broker.get_peer(&parsed_peer_id) {
                if let Some(webrtc) = peer.webrtc().lock().await.as_ref() {
                    webrtc.set_remote_answer(&sdp, &sdp_type).await?;
                }
            }
            
            Ok(None)
        }

        SignalingMessage::IceCandidate { peer_id: pid, candidate, sdp_mid, sdp_mline_index, .. } => {
            let parsed_peer_id = PeerId(pid);
            
            if let Some(peer) = broker.get_peer(&parsed_peer_id) {
                if let Some(webrtc) = peer.webrtc().lock().await.as_ref() {
                    webrtc.add_ice_candidate(&candidate, sdp_mid.as_deref(), sdp_mline_index).await?;
                }
            }
            
            Ok(None)
        }

        SignalingMessage::ConfigUpdate { quality, .. } => {
            if let Some(pid) = peer_id {
                if let Some(peer) = broker.get_peer(pid) {
                    let mut config = peer.config();
                    if let Ok(q) = quality.parse() {
                        config.quality = q;
                        peer.update_config(config);
                    }
                }
            }
            Ok(None)
        }

        SignalingMessage::AnnotationStart { stroke_id, x, y, z, color, pressure } => {
            if let (Some(pid), Some(sid)) = (peer_id, &session_id) {
                if let Some(peer) = broker.get_peer(pid) {
                    if let Some(session) = broker.get_session(sid) {
                        let point = AnnotationPoint::with_pressure(x, y, z, pressure);
                        let actual_stroke_id = session.start_annotation(
                            pid,
                            peer.display_name().to_string(),
                            (color[0], color[1], color[2]),
                            point,
                        );
                        
                        let strokes = session.get_annotations();
                        broadcast_to_session_peers(
                            &session,
                            &connections,
                            SignalingMessage::AnnotationSync { strokes },
                        );
                    }
                }
            }
            Ok(None)
        }

        SignalingMessage::AnnotationPoint { stroke_id, x, y, z, pressure } => {
            if let Some(sid) = &session_id {
                if let Some(session) = broker.get_session(sid) {
                    let point = AnnotationPoint::with_pressure(x, y, z, pressure);
                    session.add_annotation_point(&stroke_id, point);
                }
            }
            Ok(None)
        }

        SignalingMessage::AnnotationEnd { stroke_id } => {
            if let Some(sid) = &session_id {
                if let Some(session) = broker.get_session(sid) {
                    if let Some(stroke) = session.complete_annotation(&stroke_id) {
                        broadcast_to_session_peers(
                            &session,
                            connections,
                            SignalingMessage::AnnotationBroadcast { stroke },
                        );
                    }
                }
            }
            Ok(None)
        }

        SignalingMessage::AnnotationCancel { stroke_id } => {
            if let Some(sid) = &session_id {
                if let Some(session) = broker.get_session(sid) {
                    session.cancel_annotation(&stroke_id);
                }
            }
            Ok(None)
        }

        SignalingMessage::AnnotationClear => {
            if let Some(sid) = &session_id {
                if let Some(session) = broker.get_session(sid) {
                    session.clear_annotations();
                    broadcast_to_session_peers(
                        &session,
                        connections,
                        SignalingMessage::AnnotationSync { strokes: Vec::new() },
                    );
                }
            }
            Ok(None)
        }

        _ => Ok(None),
    }
}

/// 广播消息给会话中的所有 peer
fn broadcast_to_session_peers(
    session: &Arc<crate::session::Session>,
    connections: &Arc<RwLock<HashMap<PeerId, mpsc::Sender<SignalingMessage>>>>,
    message: SignalingMessage,
) {
    let peers = session.get_peers();
    let conns = connections.read();
    
    for peer in peers {
        if let Some(tx) = conns.get(peer.id()) {
            let tx = tx.clone();
            let msg = message.clone();
            tokio::spawn(async move {
                let _ = tx.send(msg).await;
            });
        }
    }
}
