import { useAppStore } from '@/store/useAppStore';
import { Text } from '@react-three/drei';
import * as THREE from 'three';

export function Markers() {
  const { markers } = useAppStore();

  return (
    <group>
      {markers.map((marker) => (
        <group key={marker.id} position={marker.position}>
          <mesh>
            <sphereGeometry args={[0.015, 16, 16]} />
            <meshBasicMaterial color={marker.color} />
          </mesh>
          <mesh>
            <sphereGeometry args={[0.03, 16, 16]} />
            <meshBasicMaterial color={marker.color} transparent opacity={0.3} />
          </mesh>
          <ringGeometry args={[0.04, 0.05, 32]} />
          <meshBasicMaterial color={marker.color} transparent opacity={0.5} side={THREE.DoubleSide} />
          
          {marker.label && (
            <Text
              position={[0, 0.06, 0]}
              fontSize={0.03}
              color={marker.color}
              anchorX="center"
              anchorY="bottom"
              outlineWidth={0.002}
              outlineColor="#000000"
            >
              {marker.label}
            </Text>
          )}
        </group>
      ))}
    </group>
  );
}
