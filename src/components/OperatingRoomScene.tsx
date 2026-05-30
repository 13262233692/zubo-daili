import { useRef } from 'react';
import { useFrame } from '@react-three/fiber';
import * as THREE from 'three';
import { PointCloudRenderer } from './PointCloudRenderer';
import { Markers } from './Markers';
import { Measurements } from './Measurements';
import { Annotations } from './Annotations';
import { BoundingBoxHelper } from './BoundingBoxHelper';
import { OperatingRoomEnvironment } from './OperatingRoomEnvironment';
import type { PointCloudFrameData } from '@/types';
import { useAppStore } from '@/store/useAppStore';

interface OperatingRoomSceneProps {
  frame: PointCloudFrameData | null;
}

export function OperatingRoomScene({ frame }: OperatingRoomSceneProps) {
  const groupRef = useRef<THREE.Group>(null);
  const { renderState } = useAppStore();

  useFrame((_, delta) => {
    if (groupRef.current) {
    }
  });

  return (
    <group ref={groupRef}>
      <ambientLight intensity={0.6} />
      <directionalLight 
        position={[5, 5, 5]} 
        intensity={0.8} 
        castShadow 
      />
      <pointLight position={[0, 3, 0]} intensity={0.5} color="#00ffff" />
      <pointLight position={[3, 1, 0]} intensity={0.3} color="#ff00ff" />
      
      <OperatingRoomEnvironment />
      
      <group position={[0, 0, 0]} rotation={[-Math.PI / 2, 0, 0]}>
        <PointCloudRenderer frame={frame} />
      </group>
      
      {renderState.boundingBox && frame && (
        <BoundingBoxHelper frame={frame} />
      )}
      
      <Markers />
      <Measurements />
      <Annotations />
    </group>
  );
}
