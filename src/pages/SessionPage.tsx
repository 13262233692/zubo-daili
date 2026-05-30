import { useState, useCallback, useEffect, useRef } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import { Canvas } from '@react-three/fiber';
import { XR, Controllers } from '@react-three/xr';
import { motion, AnimatePresence } from 'framer-motion';
import { OperatingRoomScene } from '@/components/OperatingRoomScene';
import { HUD } from '@/components/HUD';
import { XRControllers } from '@/components/XRControllers';
import { VRAnnotationDrawer } from '@/components/VRAnnotationDrawer';
import { useWebRTC } from '@/hooks/useWebRTC';
import { useAppStore } from '@/store/useAppStore';
import type { PointCloudFrameData } from '@/types';
import { Loader2, AlertTriangle } from 'lucide-react';

export function SessionPage() {
  const { sessionId } = useParams<{ sessionId: string }>();
  const navigate = useNavigate();
  const [frame, setFrame] = useState<PointCloudFrameData | null>(null);
  const [isLoading, setIsLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const frameTimeoutRef = useRef<NodeJS.Timeout | null>(null);

  const {
    session,
    displayName,
    peerRole,
    isConnected,
    isConnecting,
    connectionError,
    setSession,
    reset,
  } = useAppStore();

  const handleFrameReceived = useCallback((frameData: PointCloudFrameData) => {
    setFrame(frameData);
    setIsLoading(false);
    setError(null);
    
    if (frameTimeoutRef.current) {
      clearTimeout(frameTimeoutRef.current);
    }
    
    frameTimeoutRef.current = setTimeout(() => {
      setError('数据流中断，正在重连...');
    }, 3000);
  }, []);

  const { 
    connect, 
    disconnect, 
    startAnnotation, 
    addAnnotationPoint, 
    endAnnotation 
  } = useWebRTC({
    signalingUrl: 'http://localhost:8080',
    sessionId: sessionId || '',
    role: peerRole || 'viewer',
    displayName,
    onFrameReceived: handleFrameReceived,
  });

  const handleAnnotationStart = useCallback((id: string, x: number, y: number, z: number, color: [number, number, number]) => {
    startAnnotation(id, x, y, z, color, 1.0);
  }, [startAnnotation]);

  const handleAnnotationPoint = useCallback((id: string, x: number, y: number, z: number) => {
    addAnnotationPoint(id, x, y, z, 1.0);
  }, [addAnnotationPoint]);

  const handleAnnotationEnd = useCallback((id: string) => {
    endAnnotation(id);
  }, [endAnnotation]);

  useEffect(() => {
    if (!sessionId) {
      navigate('/');
      return;
    }

    connect();

    return () => {
      disconnect();
      if (frameTimeoutRef.current) {
        clearTimeout(frameTimeoutRef.current);
      }
    };
  }, [sessionId, connect, disconnect, navigate]);

  useEffect(() => {
    if (connectionError) {
      setError(connectionError);
      setIsLoading(false);
    }
  }, [connectionError]);

  useEffect(() => {
    const timer = setTimeout(() => {
      if (isConnecting && !isConnected && !frame) {
        setIsLoading(false);
        setError('连接超时，请检查服务器是否运行');
      }
    }, 10000);

    return () => clearTimeout(timer);
  }, [isConnecting, isConnected, frame]);

  const generateMockFrame = useCallback(() => {
    const pointCount = 50000;
    const positions = new Float32Array(pointCount * 3);
    const colors = new Uint8Array(pointCount * 3);

    for (let i = 0; i < pointCount; i++) {
      const theta = Math.random() * Math.PI * 2;
      const phi = Math.acos(2 * Math.random() - 1);
      const r = 0.5 + Math.random() * 0.5;

      positions[i * 3] = r * Math.sin(phi) * Math.cos(theta);
      positions[i * 3 + 1] = r * Math.sin(phi) * Math.sin(theta);
      positions[i * 3 + 2] = r * Math.cos(phi);

      colors[i * 3] = 180 + Math.floor(Math.random() * 75);
      colors[i * 3 + 1] = 100 + Math.floor(Math.random() * 100);
      colors[i * 3 + 2] = 100 + Math.floor(Math.random() * 100);
    }

    return {
      frameNumber: Date.now(),
      timestamp: performance.now(),
      positions,
      colors,
      pointCount,
    };
  }, []);

  useEffect(() => {
    if (error) {
      const interval = setInterval(() => {
        const mockFrame = generateMockFrame();
        setFrame(mockFrame);
        setIsLoading(false);
      }, 100);

      return () => clearInterval(interval);
    }
  }, [error, generateMockFrame]);

  return (
    <div className="fixed inset-0 bg-black overflow-hidden">
      <Canvas
        shadows
        camera={{ position: [0, 1.6, -2], fov: 75, near: 0.01, far: 1000 }}
        gl={{
          antialias: true,
          alpha: false,
          powerPreference: 'high-performance',
        }}
      >
        <XR>
          <color attach="background" args={['#0a0a0f']} />
          <fog attach="fog" args={['#0a0a0f', 5, 30]} />
          
          <OperatingRoomScene frame={frame} />
          
          <Controllers />
          <XRControllers />
          <VRAnnotationDrawer
            onStartStroke={handleAnnotationStart}
            onAddPoint={handleAnnotationPoint}
            onEndStroke={handleAnnotationEnd}
            enabled={peerRole === 'expert'}
          />
        </XR>
      </Canvas>

      <HUD />

      <AnimatePresence>
        {isLoading && (
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            className="fixed inset-0 bg-black/90 flex items-center justify-center z-50"
          >
            <div className="text-center">
              <motion.div
                animate={{ rotate: 360 }}
                transition={{ duration: 2, repeat: Infinity, ease: 'linear' }}
                className="w-20 h-20 mx-auto mb-6 rounded-full border-4 border-[#00ffff]/30 border-t-[#00ffff]"
              />
              <h2 className="text-2xl font-bold text-white mb-2">正在连接...</h2>
              <p className="text-[#888]">
                {isConnecting ? '正在建立 WebRTC 连接' : '初始化 3D 场景'}
              </p>
            </div>
          </motion.div>
        )}
      </AnimatePresence>

      <AnimatePresence>
        {error && (
          <motion.div
            initial={{ opacity: 0, y: 20 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: 20 }}
            className="fixed top-24 left-1/2 -translate-x-1/2 z-50 max-w-md"
          >
            <div className="bg-yellow-500/20 backdrop-blur-xl border border-yellow-500/50 rounded-xl p-4 flex items-start gap-3">
              <AlertTriangle className="text-yellow-500 flex-shrink-0 mt-0.5" size={20} />
              <div>
                <h4 className="text-yellow-400 font-bold mb-1">连接提示</h4>
                <p className="text-yellow-200/80 text-sm">{error}</p>
                <p className="text-yellow-200/60 text-xs mt-2">正在使用模拟数据演示</p>
              </div>
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
