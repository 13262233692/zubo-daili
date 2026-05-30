import { useMemo } from 'react';
import * as THREE from 'three';
import type { PointCloudFrameData } from '@/types';
import { calculatePointBounds } from '@/utils/pointCloudDecoder';

interface BoundingBoxHelperProps {
  frame: PointCloudFrameData;
}

export function BoundingBoxHelper({ frame }: BoundingBoxHelperProps) {
  const box = useMemo(() => {
    const bounds = calculatePointBounds(frame.positions);
    
    const geometry = new THREE.BufferGeometry();
    const vertices = new Float32Array([
      bounds.min[0], bounds.min[1], bounds.min[2],
      bounds.max[0], bounds.min[1], bounds.min[2],
      bounds.max[0], bounds.min[1], bounds.min[2],
      bounds.max[0], bounds.max[1], bounds.min[2],
      bounds.max[0], bounds.max[1], bounds.min[2],
      bounds.min[0], bounds.max[1], bounds.min[2],
      bounds.min[0], bounds.max[1], bounds.min[2],
      bounds.min[0], bounds.min[1], bounds.min[2],
      
      bounds.min[0], bounds.min[1], bounds.max[2],
      bounds.max[0], bounds.min[1], bounds.max[2],
      bounds.max[0], bounds.min[1], bounds.max[2],
      bounds.max[0], bounds.max[1], bounds.max[2],
      bounds.max[0], bounds.max[1], bounds.max[2],
      bounds.min[0], bounds.max[1], bounds.max[2],
      bounds.min[0], bounds.max[1], bounds.max[2],
      bounds.min[0], bounds.min[1], bounds.max[2],
      
      bounds.min[0], bounds.min[1], bounds.min[2],
      bounds.min[0], bounds.min[1], bounds.max[2],
      bounds.max[0], bounds.min[1], bounds.min[2],
      bounds.max[0], bounds.min[1], bounds.max[2],
      bounds.max[0], bounds.max[1], bounds.min[2],
      bounds.max[0], bounds.max[1], bounds.max[2],
      bounds.min[0], bounds.max[1], bounds.min[2],
      bounds.min[0], bounds.max[1], bounds.max[2],
    ]);
    
    geometry.setAttribute('position', new THREE.BufferAttribute(vertices, 3));
    
    return geometry;
  }, [frame.positions]);

  const size = useMemo(() => {
    const bounds = calculatePointBounds(frame.positions);
    return {
      x: bounds.max[0] - bounds.min[0],
      y: bounds.max[1] - bounds.min[1],
      z: bounds.max[2] - bounds.min[2],
    };
  }, [frame.positions]);

  return (
    <group rotation={[-Math.PI / 2, 0, 0]}>
      <lineSegments geometry={box}>
        <lineBasicMaterial color="#00ffff" transparent opacity={0.8} linewidth={2} />
      </lineSegments>
    </group>
  );
}
