import { useAppStore } from '@/store/useAppStore';
import { Line, Text } from '@react-three/drei';
import * as THREE from 'three';

export function Measurements() {
  const { measurements } = useAppStore();

  return (
    <group>
      {measurements.map((m) => {
        const midPoint: [number, number, number] = [
          (m.start[0] + m.end[0]) / 2,
          (m.start[1] + m.end[1]) / 2,
          (m.start[2] + m.end[2]) / 2,
        ];

        return (
          <group key={m.id}>
            <Line
              points={[m.start, m.end]}
              color={m.color}
              lineWidth={2}
              transparent
              opacity={0.8}
            />
            
            <mesh position={m.start}>
              <sphereGeometry args={[0.01, 16, 16]} />
              <meshBasicMaterial color={m.color} />
            </mesh>
            
            <mesh position={m.end}>
              <sphereGeometry args={[0.01, 16, 16]} />
              <meshBasicMaterial color={m.color} />
            </mesh>
            
            <Text
              position={midPoint}
              fontSize={0.025}
              color={m.color}
              anchorX="center"
              anchorY="middle"
              outlineWidth={0.002}
              outlineColor="#000000"
            >
              {m.distance.toFixed(3)} m
            </Text>
          </group>
        );
      })}
    </group>
  );
}
