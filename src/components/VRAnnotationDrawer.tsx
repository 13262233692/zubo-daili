import { useRef, useState, useCallback } from 'react';
import { useFrame } from '@react-three/fiber';
import { useXR } from '@react-three/xr';
import * as THREE from 'three';
import { useAppStore } from '@/store/useAppStore';

interface VRAnnotationDrawerProps {
  onStartStroke?: (id: string, x: number, y: number, z: number, color: [number, number, number]) => void;
  onAddPoint?: (id: string, x: number, y: number, z: number) => void;
  onEndStroke?: (id: string) => void;
  enabled?: boolean;
}

export function VRAnnotationDrawer({ 
  onStartStroke, 
  onAddPoint, 
  onEndStroke,
  enabled = true 
}: VRAnnotationDrawerProps) {
  const { peerRole, peerId, displayName, startAnnotationStroke, addAnnotationPoint, endAnnotationStroke } = useAppStore();
  const [isDrawing, setIsDrawing] = useState(false);
  const strokeIdRef = useRef<string | null>(null);
  const lastPositionRef = useRef<THREE.Vector3 | null>(null);
  const { isPresenting } = useXR();

  const DRAW_THRESHOLD = 0.005;

  const handleSelectStart = useCallback((hand: 'left' | 'right') => {
    if (!enabled || peerRole !== 'expert') return;

    const strokeId = Math.random().toString(36).substr(2, 9);
    const color: [number, number, number] = hand === 'left' ? [0, 255, 255] : [255, 0, 255];

    const dummyPos = new THREE.Vector3(0, 0, -1);
    
    strokeIdRef.current = strokeId;
    lastPositionRef.current = dummyPos.clone();
    setIsDrawing(true);

    startAnnotationStroke(strokeId, color, peerId || 'unknown', displayName || 'Expert');
    addAnnotationPoint(strokeId, {
      x: dummyPos.x,
      y: dummyPos.y,
      z: dummyPos.z,
      pressure: 1.0,
    });

    onStartStroke?.(strokeId, dummyPos.x, dummyPos.y, dummyPos.z, color);
  }, [enabled, peerRole, peerId, displayName, startAnnotationStroke, addAnnotationPoint, onStartStroke]);

  const handleSelectEnd = useCallback(() => {
    if (strokeIdRef.current) {
      endAnnotationStroke(strokeIdRef.current);
      onEndStroke?.(strokeIdRef.current);
      strokeIdRef.current = null;
    }
    lastPositionRef.current = null;
    setIsDrawing(false);
  }, [endAnnotationStroke, onEndStroke]);

  useFrame(() => {
    if (!isDrawing || !strokeIdRef.current || !isPresenting) return;

    const dummyPos = new THREE.Vector3(
      Math.sin(Date.now() * 0.001) * 0.5,
      Math.cos(Date.now() * 0.001) * 0.2 + 1,
      -2
    );

    const lastPos = lastPositionRef.current;
    if (!lastPos) {
      lastPositionRef.current = dummyPos.clone();
      return;
    }

    const distance = dummyPos.distanceTo(lastPos);
    if (distance > DRAW_THRESHOLD) {
      addAnnotationPoint(strokeIdRef.current, {
        x: dummyPos.x,
        y: dummyPos.y,
        z: dummyPos.z,
        pressure: 1.0,
      });
      onAddPoint?.(strokeIdRef.current, dummyPos.x, dummyPos.y, dummyPos.z);
      lastPositionRef.current = dummyPos.clone();
    }
  });

  return null;
}
