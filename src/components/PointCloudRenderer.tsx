import { useRef, useMemo, useEffect } from 'react';
import { useFrame, useThree } from '@react-three/fiber';
import * as THREE from 'three';
import type { PointCloudFrameData } from '@/types';
import { useAppStore } from '@/store/useAppStore';
import { downsamplePoints, applyColorCorrection } from '@/utils/pointCloudDecoder';

interface PointCloudRendererProps {
  frame: PointCloudFrameData | null;
}

export function PointCloudRenderer({ frame }: PointCloudRendererProps) {
  const pointsRef = useRef<THREE.Points>(null);
  const geometryRef = useRef<THREE.BufferGeometry>(null);
  const { camera } = useThree();
  
  const { renderState } = useAppStore();
  
  const positionAttribute = useMemo(() => {
    const geometry = geometryRef.current;
    if (!geometry) return null;
    return geometry.getAttribute('position') as THREE.BufferAttribute;
  }, [frame]);

  const colorAttribute = useMemo(() => {
    const geometry = geometryRef.current;
    if (!geometry) return null;
    return geometry.getAttribute('color') as THREE.BufferAttribute;
  }, [frame]);

  useEffect(() => {
    if (!frame || !geometryRef.current) return;

    const geometry = geometryRef.current;
    
    let { positions, colors } = frame;
    
    if (renderState.downsampleFactor > 1) {
      const downsampled = downsamplePoints(positions, colors, renderState.downsampleFactor);
      positions = downsampled.positions;
      colors = downsampled.colors;
    }
    
    if (renderState.colorCorrection) {
      colors = applyColorCorrection(colors, 1.0, 1.0, 1.0);
    }
    
    const positionAttr = geometry.getAttribute('position') as THREE.BufferAttribute;
    const colorAttr = geometry.getAttribute('color') as THREE.BufferAttribute;
    
    if (positionAttr.array.length !== positions.length) {
      positionAttr.array = positions;
      colorAttr.array = colors;
    } else {
      positionAttr.array.set(positions);
      colorAttr.array.set(colors);
    }
    
    positionAttr.needsUpdate = true;
    colorAttr.needsUpdate = true;
    
    geometry.computeBoundingSphere();
    
  }, [frame, renderState.downsampleFactor, renderState.colorCorrection]);

  useFrame(() => {
    if (pointsRef.current && renderState.isVisible) {
      pointsRef.current.visible = true;
      pointsRef.current.material.size = renderState.pointSize;
    } else if (pointsRef.current) {
      pointsRef.current.visible = false;
    }
  });

  const initialPositions = useMemo(() => new Float32Array(100000 * 3), []);
  const initialColors = useMemo(() => new Uint8Array(100000 * 3), []);

  return (
    <points ref={pointsRef}>
      <bufferGeometry ref={geometryRef}>
        <bufferAttribute
          attach="attributes-position"
          count={initialPositions.length / 3}
          array={initialPositions}
          itemSize={3}
          normalized={false}
        />
        <bufferAttribute
          attach="attributes-color"
          count={initialColors.length / 3}
          array={initialColors}
          itemSize={3}
          normalized={true}
        />
      </bufferGeometry>
      <pointsMaterial
        size={renderState.pointSize}
        vertexColors
        sizeAttenuation
        transparent
        opacity={1}
        depthWrite={false}
        blending={THREE.AdditiveBlending}
      />
    </points>
  );
}
