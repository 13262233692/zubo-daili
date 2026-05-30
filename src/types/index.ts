export type PeerRole = 'expert' | 'viewer';

export type SessionStatus = 'waiting' | 'live' | 'ended';

export type StreamQuality = 'low' | 'medium' | 'high';

export interface SessionInfo {
  id: string;
  title: string;
  status: SessionStatus;
  peer_count: number;
  current_fps: number;
  latest_frame_number: number;
  buffer_size: number;
  created_at: number;
}

export interface SignalingMessage {
  type: 'join' | 'join_response' | 'offer' | 'answer' | 'ice_candidate' | 
        'config_update' | 'list_sessions' | 'sessions_list' | 'error' | 'ping' | 'pong' |
        'annotation_start' | 'annotation_point' | 'annotation_end' | 
        'annotation_cancel' | 'annotation_clear' | 'annotation_sync' | 'annotation_broadcast';
  session_id?: string;
  peer_id?: string;
  payload?: any;
  stroke_id?: string;
  x?: number;
  y?: number;
  z?: number;
  color?: [number, number, number];
  pressure?: number;
  strokes?: AnnotationStroke[];
  stroke?: AnnotationStroke;
}

export interface AnnotationPointData {
  x: number;
  y: number;
  z: number;
  pressure: number;
}

export interface AnnotationStroke {
  id: string;
  points: AnnotationPointData[];
  color: [number, number, number];
  width: number;
  peer_id: string;
  display_name: string;
  created_at: number;
  is_complete: boolean;
}

export interface JoinMessage extends SignalingMessage {
  type: 'join';
  session_id: string;
  payload: {
    role: PeerRole;
    display_name: string;
    password?: string;
  };
}

export interface JoinResponse extends SignalingMessage {
  type: 'join_response';
  success: boolean;
  peer_id?: string;
  session_id?: string;
  error?: string;
}

export interface PointCloudFrameData {
  frameNumber: number;
  timestamp: number;
  positions: Float32Array;
  colors: Uint8Array;
  pointCount: number;
}

export interface StreamStats {
  fps: number;
  bitrate: number;
  latency: number;
  jitter: number;
  packetLoss: number;
  pointCount: number;
}

export interface XRState {
  isSupported: boolean;
  isImmersive: boolean;
  isEntering: boolean;
  error: string | null;
  session: XRSession | null;
  referenceSpace: XRReferenceSpace | null;
}

export interface PointCloudRenderState {
  isVisible: boolean;
  pointSize: number;
  downsampleFactor: number;
  colorCorrection: boolean;
  boundingBox: boolean;
}

export interface Marker {
  id: string;
  position: [number, number, number];
  color: string;
  label: string;
  creator: string;
  timestamp: number;
}

export interface Measurement {
  id: string;
  start: [number, number, number];
  end: [number, number, number];
  distance: number;
  color: string;
  creator: string;
}

export interface PeerInfo {
  id: string;
  role: PeerRole;
  display_name: string;
  connected: boolean;
  joined_at: number;
  position?: [number, number, number];
  rotation?: [number, number, number, number];
}

export interface ControlCommand {
  command: 'request_key_frame' | 'pause' | 'resume' | 'set_quality' | 'set_fps_limit' | 'reset_connection';
  quality?: string;
  fps?: number;
}

export interface MetricsSnapshot {
  frames_received: number;
  frames_buffered: number;
  frames_sent: number;
  bytes_received: number;
  bytes_sent: number;
  peers_connected: number;
  peers_disconnected: number;
  current_peers: number;
  current_fps: number;
  current_latency_ms: number;
}
