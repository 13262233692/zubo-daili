import { create } from 'zustand';
import type { 
  SessionInfo, 
  StreamStats, 
  XRState, 
  PointCloudRenderState, 
  Marker, 
  Measurement,
  PeerInfo,
  PeerRole,
  StreamQuality,
  AnnotationStroke,
  AnnotationPointData
} from '@/types';

interface AppState {
  session: SessionInfo | null;
  peerId: string | null;
  peerRole: PeerRole | null;
  displayName: string;
  isConnected: boolean;
  isConnecting: boolean;
  connectionError: string | null;
  
  streamStats: StreamStats;
  streamQuality: StreamQuality;
  isPaused: boolean;
  
  xrState: XRState;
  renderState: PointCloudRenderState;
  
  markers: Marker[];
  measurements: Measurement[];
  annotations: AnnotationStroke[];
  activeStrokeId: string | null;
  peers: PeerInfo[];
  
  setSession: (session: SessionInfo | null) => void;
  setPeerId: (id: string | null) => void;
  setPeerRole: (role: PeerRole | null) => void;
  setDisplayName: (name: string) => void;
  setConnected: (connected: boolean) => void;
  setConnecting: (connecting: boolean) => void;
  setConnectionError: (error: string | null) => void;
  
  updateStreamStats: (stats: Partial<StreamStats>) => void;
  setStreamQuality: (quality: StreamQuality) => void;
  setPaused: (paused: boolean) => void;
  
  setXRState: (state: Partial<XRState>) => void;
  setRenderState: (state: Partial<PointCloudRenderState>) => void;
  
  addMarker: (marker: Omit<Marker, 'id' | 'timestamp'>) => void;
  removeMarker: (id: string) => void;
  clearMarkers: () => void;
  
  addMeasurement: (measurement: Omit<Measurement, 'id'>) => void;
  removeMeasurement: (id: string) => void;
  clearMeasurements: () => void;
  
  startAnnotationStroke: (id: string, color: [number, number, number], peerId: string, displayName: string) => void;
  addAnnotationPoint: (strokeId: string, point: AnnotationPointData) => void;
  endAnnotationStroke: (strokeId: string) => void;
  cancelAnnotationStroke: (strokeId: string) => void;
  clearAnnotations: () => void;
  setAnnotations: (annotations: AnnotationStroke[]) => void;
  setActiveStrokeId: (id: string | null) => void;
  
  setPeers: (peers: PeerInfo[]) => void;
  updatePeer: (peer: Partial<PeerInfo> & { id: string }) => void;
  
  reset: () => void;
}

export const useAppStore = create<AppState>((set, get) => ({
  session: null,
  peerId: null,
  peerRole: null,
  displayName: '',
  isConnected: false,
  isConnecting: false,
  connectionError: null,
  
  streamStats: {
    fps: 0,
    bitrate: 0,
    latency: 0,
    jitter: 0,
    packetLoss: 0,
    pointCount: 0,
  },
  streamQuality: 'high',
  isPaused: false,
  
  xrState: {
    isSupported: false,
    isImmersive: false,
    isEntering: false,
    error: null,
    session: null,
    referenceSpace: null,
  },
  renderState: {
    isVisible: true,
    pointSize: 0.003,
    downsampleFactor: 1,
    colorCorrection: true,
    boundingBox: false,
  },
  
  markers: [],
  measurements: [],
  annotations: [],
  activeStrokeId: null,
  peers: [],
  
  setSession: (session) => set({ session }),
  setPeerId: (id) => set({ peerId: id }),
  setPeerRole: (role) => set({ peerRole: role }),
  setDisplayName: (name) => set({ displayName: name }),
  setConnected: (connected) => set({ isConnected: connected }),
  setConnecting: (connecting) => set({ isConnecting: connecting }),
  setConnectionError: (error) => set({ connectionError: error }),
  
  updateStreamStats: (stats) => 
    set((state) => ({
      streamStats: { ...state.streamStats, ...stats },
    })),
  
  setStreamQuality: (quality) => set({ streamQuality: quality }),
  setPaused: (paused) => set({ isPaused: paused }),
  
  setXRState: (state) => 
    set((prev) => ({
      xrState: { ...prev.xrState, ...state },
    })),
  
  setRenderState: (state) =>
    set((prev) => ({
      renderState: { ...prev.renderState, ...state },
    })),
  
  addMarker: (marker) =>
    set((state) => ({
      markers: [
        ...state.markers,
        {
          ...marker,
          id: Math.random().toString(36).substr(2, 9),
          timestamp: Date.now(),
        },
      ],
    })),
  
  removeMarker: (id) =>
    set((state) => ({
      markers: state.markers.filter((m) => m.id !== id),
    })),
  
  clearMarkers: () => set({ markers: [] }),
  
  addMeasurement: (measurement) =>
    set((state) => ({
      measurements: [
        ...state.measurements,
        {
          ...measurement,
          id: Math.random().toString(36).substr(2, 9),
        },
      ],
    })),
  
  removeMeasurement: (id) =>
    set((state) => ({
      measurements: state.measurements.filter((m) => m.id !== id),
    })),
  
  clearMeasurements: () => set({ measurements: [] }),
  
  startAnnotationStroke: (id, color, peerId, displayName) =>
    set((state) => ({
      activeStrokeId: id,
      annotations: [
        ...state.annotations,
        {
          id,
          color,
          points: [],
          width: 0.005,
          peer_id: peerId,
          display_name: displayName,
          created_at: Date.now(),
          is_complete: false,
        },
      ],
    })),
  
  addAnnotationPoint: (strokeId, point) =>
    set((state) => ({
      annotations: state.annotations.map((a) =>
        a.id === strokeId
          ? { ...a, points: [...a.points, point] }
          : a
      ),
    })),
  
  endAnnotationStroke: (strokeId) =>
    set((state) => ({
      activeStrokeId: state.activeStrokeId === strokeId ? null : state.activeStrokeId,
      annotations: state.annotations.map((a) =>
        a.id === strokeId ? { ...a, is_complete: true } : a
      ),
    })),
  
  cancelAnnotationStroke: (strokeId) =>
    set((state) => ({
      activeStrokeId: state.activeStrokeId === strokeId ? null : state.activeStrokeId,
      annotations: state.annotations.filter((a) => a.id !== strokeId),
    })),
  
  clearAnnotations: () => set({ annotations: [], activeStrokeId: null }),
  
  setAnnotations: (annotations) => set({ annotations }),
  
  setActiveStrokeId: (id) => set({ activeStrokeId: id }),
  
  setPeers: (peers) => set({ peers }),
  
  updatePeer: (peer) =>
    set((state) => ({
      peers: state.peers.map((p) =>
        p.id === peer.id ? { ...p, ...peer } : p
      ),
    })),
  
  reset: () =>
    set({
      session: null,
      peerId: null,
      peerRole: null,
      isConnected: false,
      isConnecting: false,
      connectionError: null,
      streamStats: {
        fps: 0,
        bitrate: 0,
        latency: 0,
        jitter: 0,
        packetLoss: 0,
        pointCount: 0,
      },
      isPaused: false,
      markers: [],
      measurements: [],
      annotations: [],
      activeStrokeId: null,
      peers: [],
    }),
}));
