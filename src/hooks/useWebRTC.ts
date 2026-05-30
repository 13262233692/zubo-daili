import { useRef, useCallback, useEffect } from 'react';
import SimplePeer from 'simple-peer';
import type { 
  SignalingMessage, 
  JoinResponse,
  PointCloudFrameData,
  StreamQuality,
  AnnotationStroke
} from '@/types';
import { useAppStore } from '@/store/useAppStore';
import { decompressFrame, isCompressed } from '@/utils/pointCloudDecoder';

interface UseWebRTCProps {
  signalingUrl: string;
  sessionId: string;
  role: 'expert' | 'viewer';
  displayName: string;
  onFrameReceived: (frame: PointCloudFrameData) => void;
}

export function useWebRTC({
  signalingUrl,
  sessionId,
  role,
  displayName,
  onFrameReceived,
}: UseWebRTCProps) {
  const wsRef = useRef<WebSocket | null>(null);
  const peerRef = useRef<SimplePeer.Instance | null>(null);
  const dataChannelRef = useRef<RTCDataChannel | null>(null);
  const frameBufferRef = useRef<Map<number, PointCloudFrameData>>(new Map());
  
  const {
    setConnected,
    setConnecting,
    setConnectionError,
    setPeerId,
    updateStreamStats,
    setStreamQuality,
    setAnnotations,
    startAnnotationStroke,
    addAnnotationPoint: storeAddAnnotationPoint,
    endAnnotationStroke,
  } = useAppStore();
  
  const lastFrameTimeRef = useRef<number>(0);
  const frameCountRef = useRef<number>(0);
  const bytesReceivedRef = useRef<number>(0);

  const connect = useCallback(async () => {
    setConnecting(true);
    setConnectionError(null);

    try {
      const wsUrl = signalingUrl.replace('http', 'ws').replace('https', 'wss') + '/ws';
      const ws = new WebSocket(wsUrl);
      wsRef.current = ws;

      ws.onopen = () => {
        console.log('[WebRTC] WebSocket connected');
        sendSignalingMessage({
          type: 'join',
          session_id: sessionId,
          payload: {
            role,
            display_name: displayName,
          },
        });
      };

      ws.onmessage = async (event) => {
        try {
          const message: SignalingMessage = JSON.parse(event.data);
          await handleSignalingMessage(message);
        } catch (e) {
          console.error('[WebRTC] Failed to parse message:', e);
        }
      };

      ws.onerror = (error) => {
        console.error('[WebRTC] WebSocket error:', error);
        setConnectionError('WebSocket connection error');
      };

      ws.onclose = () => {
        console.log('[WebRTC] WebSocket disconnected');
        setConnected(false);
      };

    } catch (e) {
      console.error('[WebRTC] Connection error:', e);
      setConnectionError('Failed to establish connection');
      setConnecting(false);
    }
  }, [signalingUrl, sessionId, role, displayName, setConnecting, setConnectionError]);

  const sendSignalingMessage = useCallback((message: SignalingMessage) => {
    if (wsRef.current?.readyState === WebSocket.OPEN) {
      wsRef.current.send(JSON.stringify(message));
    }
  }, []);

  const handleSignalingMessage = useCallback(async (message: SignalingMessage) => {
    switch (message.type) {
      case 'join_response': {
        const response = message as JoinResponse;
        if (response.success && response.peer_id) {
          setPeerId(response.peer_id);
          createPeerConnection(response.peer_id);
        } else {
          setConnectionError(response.error || 'Failed to join session');
          setConnecting(false);
        }
        break;
      }

      case 'offer': {
        if (message.payload?.sdp) {
          await handleOffer(message.payload.sdp, message.payload.sdp_type);
        }
        break;
      }

      case 'answer': {
        if (message.payload?.sdp && peerRef.current) {
          await peerRef.current.signal({
            type: 'answer',
            sdp: message.payload.sdp,
          });
        }
        break;
      }

      case 'ice_candidate': {
        if (message.payload?.candidate && peerRef.current) {
          await peerRef.current.signal({
            type: 'candidate',
            candidate: message.payload,
          });
        }
        break;
      }

      case 'error': {
        setConnectionError(message.payload?.message || 'Server error');
        break;
      }

      case 'annotation_sync': {
        if (message.strokes) {
          setAnnotations(message.strokes);
        }
        break;
      }

      case 'annotation_broadcast': {
        if (message.stroke) {
          const stroke = message.stroke as AnnotationStroke;
          if (stroke.is_complete) {
            endAnnotationStroke(stroke.id);
          }
        }
        break;
      }
    }
  }, [setPeerId, setConnectionError, setConnecting, setAnnotations, endAnnotationStroke]);

  const createPeerConnection = useCallback((peerId: string) => {
    console.log('[WebRTC] Creating peer connection for:', peerId);

    const peer = new SimplePeer({
      initiator: false,
      trickle: true,
      config: {
        iceServers: [
          { urls: 'stun:stun.l.google.com:19302' },
          { urls: 'stun:stun1.l.google.com:19302' },
        ],
      },
    });

    peerRef.current = peer;

    peer.on('signal', (data) => {
      if (data.type === 'offer') {
        sendSignalingMessage({
          type: 'offer',
          peer_id: peerId,
          session_id: sessionId,
          payload: {
            sdp: data.sdp,
            sdp_type: data.type,
          },
        });
      } else if (data.type === 'candidate') {
        sendSignalingMessage({
          type: 'ice_candidate',
          peer_id: peerId,
          session_id: sessionId,
          payload: data.candidate,
        });
      }
    });

    peer.on('connect', () => {
      console.log('[WebRTC] Peer connection established');
      setConnected(true);
      setConnecting(false);
      setupDataChannel();
    });

    peer.on('data', (data) => {
      handleDataChannelMessage(data);
    });

    peer.on('stream', (stream) => {
      console.log('[WebRTC] Received media stream');
    });

    peer.on('close', () => {
      console.log('[WebRTC] Peer connection closed');
      setConnected(false);
    });

    peer.on('error', (err) => {
      console.error('[WebRTC] Peer connection error:', err);
      setConnectionError('Peer connection error');
    });

  }, [sessionId, sendSignalingMessage, setConnected, setConnecting, setConnectionError]);

  const setupDataChannel = useCallback(() => {
    const pc = (peerRef.current as any)?._pc as RTCPeerConnection;
    if (!pc) return;

    pc.ondatachannel = (event) => {
      console.log('[WebRTC] Data channel received:', event.channel.label);
      const channel = event.channel;
      dataChannelRef.current = channel;

      channel.onopen = () => {
        console.log('[WebRTC] Data channel open');
      };

      channel.onmessage = (event) => {
        handleDataChannelMessage(event.data);
      };

      channel.onerror = (err) => {
        console.error('[WebRTC] Data channel error:', err);
      };
    };
  }, []);

  const handleDataChannelMessage = useCallback((data: ArrayBuffer | Buffer) => {
    try {
      const bytes = new Uint8Array(data);
      bytesReceivedRef.current += bytes.length;

      if (bytes.length < 8) return;

      const magic = new DataView(bytes.buffer).getUint32(0, true);
      if (magic !== 0x53555247) {
        return;
      }

      const compressedLength = new DataView(bytes.buffer).getUint32(4, true);
      const compressedData = bytes.slice(8, 8 + compressedLength);

      let frameData: Uint8Array;
      if (isCompressed(compressedData)) {
        frameData = decompressFrame(compressedData);
      } else {
        frameData = compressedData;
      }

      const frame = decodeFrameData(frameData);
      if (frame) {
        const now = performance.now();
        const delta = now - lastFrameTimeRef.current;
        
        if (delta >= 1000) {
          const fps = Math.round((frameCountRef.current * 1000) / delta);
          const bitrate = Math.round((bytesReceivedRef.current * 8) / delta);
          
          updateStreamStats({
            fps,
            bitrate,
            pointCount: frame.pointCount,
          });
          
          frameCountRef.current = 0;
          bytesReceivedRef.current = 0;
          lastFrameTimeRef.current = now;
        }
        
        frameCountRef.current++;
        onFrameReceived(frame);
      }
    } catch (e) {
      console.error('[WebRTC] Failed to process frame:', e);
    }
  }, [onFrameReceived, updateStreamStats]);

  const decodeFrameData = useCallback((data: Uint8Array): PointCloudFrameData | null => {
    if (data.length < 20) return null;

    const view = new DataView(data.buffer);
    let offset = 0;

    const frameNumber = view.getUint32(offset, true);
    offset += 4;
    
    offset += 4;
    
    const timestamp = view.getFloat64(offset, true);
    offset += 8;
    
    const pointCount = view.getUint32(offset, true);
    offset += 4;

    const positions = new Float32Array(pointCount * 3);
    const colors = new Uint8Array(pointCount * 3);

    for (let i = 0; i < pointCount; i++) {
      const pointOffset = offset + i * 16;
      
      positions[i * 3] = view.getFloat32(pointOffset, true);
      positions[i * 3 + 1] = view.getFloat32(pointOffset + 4, true);
      positions[i * 3 + 2] = view.getFloat32(pointOffset + 8, true);
      
      colors[i * 3] = view.getUint8(pointOffset + 12);
      colors[i * 3 + 1] = view.getUint8(pointOffset + 13);
      colors[i * 3 + 2] = view.getUint8(pointOffset + 14);
    }

    return {
      frameNumber,
      timestamp,
      positions,
      colors,
      pointCount,
    };
  }, []);

  const handleOffer = useCallback(async (sdp: string, type: string) => {
    if (!peerRef.current) return;
    
    await peerRef.current.signal({
      type: 'offer',
      sdp,
    });
  }, []);

  const setQuality = useCallback((quality: StreamQuality) => {
    setStreamQuality(quality);
    sendSignalingMessage({
      type: 'config_update',
      payload: {
        quality,
      },
    });
  }, [sendSignalingMessage, setStreamQuality]);

  const startAnnotation = useCallback((strokeId: string, x: number, y: number, z: number, color: [number, number, number], pressure: number = 1.0) => {
    sendSignalingMessage({
      type: 'annotation_start',
      stroke_id: strokeId,
      x,
      y,
      z,
      color,
      pressure,
    });
  }, [sendSignalingMessage]);

  const addAnnotationPoint = useCallback((strokeId: string, x: number, y: number, z: number, pressure: number = 1.0) => {
    sendSignalingMessage({
      type: 'annotation_point',
      stroke_id: strokeId,
      x,
      y,
      z,
      pressure,
    });
  }, [sendSignalingMessage]);

  const endAnnotation = useCallback((strokeId: string) => {
    sendSignalingMessage({
      type: 'annotation_end',
      stroke_id: strokeId,
    });
  }, [sendSignalingMessage]);

  const cancelAnnotation = useCallback((strokeId: string) => {
    sendSignalingMessage({
      type: 'annotation_cancel',
      stroke_id: strokeId,
    });
  }, [sendSignalingMessage]);

  const clearAnnotations = useCallback(() => {
    sendSignalingMessage({
      type: 'annotation_clear',
    });
  }, [sendSignalingMessage]);

  const disconnect = useCallback(() => {
    if (peerRef.current) {
      peerRef.current.destroy();
      peerRef.current = null;
    }
    
    if (wsRef.current) {
      wsRef.current.close();
      wsRef.current = null;
    }
    
    dataChannelRef.current = null;
    frameBufferRef.current.clear();
    
    setConnected(false);
    setConnecting(false);
  }, [setConnected, setConnecting]);

  useEffect(() => {
    return () => {
      disconnect();
    };
  }, [disconnect]);

  return {
    connect,
    disconnect,
    setQuality,
    sendSignalingMessage,
    startAnnotation,
    addAnnotationPoint,
    endAnnotation,
    cancelAnnotation,
    clearAnnotations,
  };
}
