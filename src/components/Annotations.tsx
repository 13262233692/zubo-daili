import { useMemo } from 'react';
import * as THREE from 'three';
import { useAppStore } from '@/store/useAppStore';
import type { AnnotationStroke } from '@/types';

function AnnotationLine({ stroke }: { stroke: AnnotationStroke }) {
  const geometry = useMemo(() => {
    const geo = new THREE.BufferGeometry();
    const positions = new Float32Array(stroke.points.length * 3);
    
    stroke.points.forEach((p, i) => {
      positions[i * 3] = p.x;
      positions[i * 3 + 1] = p.y;
      positions[i * 3 + 2] = p.z;
    });
    
    geo.setAttribute('position', new THREE.BufferAttribute(positions, 3));
    return geo;
  }, [stroke.points]);

  const color = useMemo(() => {
    return `rgb(${stroke.color[0]}, ${stroke.color[1]}, ${stroke.color[2]})`;
  }, [stroke.color]);

  if (stroke.points.length < 2) {
    return null;
  }

  return (
    <group>
      <primitive object={new THREE.Line(geometry, new THREE.LineBasicMaterial({ 
        color,
        transparent: true,
        opacity: 0.9,
      }))} />
      
      {stroke.points.map((point, i) => (
        <mesh key={i} position={[point.x, point.y, point.z]}>
          <sphereGeometry args={[stroke.width * 0.5, 8, 8]} />
          <meshBasicMaterial color={color} transparent opacity={0.8} />
        </mesh>
      ))}
    </group>
  );
}

export function Annotations() {
  const { annotations } = useAppStore();

  return (
    <group>
      {annotations.map((stroke) => (
        <AnnotationLine key={stroke.id} stroke={stroke} />
      ))}
    </group>
  );
}
