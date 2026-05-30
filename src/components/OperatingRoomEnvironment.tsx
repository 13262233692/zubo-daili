import { useRef } from 'react';
import { useFrame } from '@react-three/fiber';
import * as THREE from 'three';

export function OperatingRoomEnvironment() {
  const floorRef = useRef<THREE.Mesh>(null);
  const ceilingRef = useRef<THREE.Mesh>(null);
  const gridRef = useRef<THREE.GridHelper>(null);

  useFrame((_, delta) => {
    if (gridRef.current) {
      gridRef.current.material.opacity = 0.3 + Math.sin(performance.now() * 0.001) * 0.1;
    }
  });

  return (
    <group>
      <mesh ref={floorRef} rotation={[-Math.PI / 2, 0, 0]} position={[0, 0, 0]} receiveShadow>
        <planeGeometry args={[20, 20]} />
        <meshStandardMaterial 
          color="#1a1a2e" 
          metalness={0.8}
          roughness={0.2}
        />
      </mesh>
      
      <mesh ref={ceilingRef} rotation={[Math.PI / 2, 0, 0]} position={[0, 4, 0]}>
        <planeGeometry args={[20, 20]} />
        <meshStandardMaterial 
          color="#0f0f1a" 
          metalness={0.5}
          roughness={0.5}
        />
      </mesh>
      
      <gridHelper 
        ref={gridRef}
        args={[20, 40, '#00ffff', '#006666']} 
        position={[0, 0.01, 0]}
      />
      
      <mesh position={[-10, 2, 0]}>
        <boxGeometry args={[0.1, 4, 20]} />
        <meshStandardMaterial color="#16213e" metalness={0.7} roughness={0.3} />
      </mesh>
      
      <mesh position={[10, 2, 0]}>
        <boxGeometry args={[0.1, 4, 20]} />
        <meshStandardMaterial color="#16213e" metalness={0.7} roughness={0.3} />
      </mesh>
      
      <mesh position={[0, 2, -10]}>
        <boxGeometry args={[20, 4, 0.1]} />
        <meshStandardMaterial color="#16213e" metalness={0.7} roughness={0.3} />
      </mesh>
      
      <mesh position={[0, 2, 10]}>
        <boxGeometry args={[20, 4, 0.1]} />
        <meshStandardMaterial color="#16213e" metalness={0.7} roughness={0.3} />
      </mesh>
      
      <mesh position={[-2, 2.8, -2]}>
        <boxGeometry args={[0.05, 0.05, 0.05]} />
        <meshBasicMaterial color="#00ffff" />
      </mesh>
      <pointLight position={[-2, 2.8, -2]} intensity={0.5} color="#00ffff" distance={5} />
      
      <mesh position={[2, 2.8, -2]}>
        <boxGeometry args={[0.05, 0.05, 0.05]} />
        <meshBasicMaterial color="#ff00ff" />
      </mesh>
      <pointLight position={[2, 2.8, -2]} intensity={0.5} color="#ff00ff" distance={5} />
      
      <mesh position={[-3, 0.5, -8]}>
        <boxGeometry args={[1, 1, 0.5]} />
        <meshStandardMaterial color="#1a1a2e" metalness={0.9} roughness={0.1} emissive="#003333" />
      </mesh>
      
      <mesh position={[3, 0.5, -8]}>
        <boxGeometry args={[1, 1, 0.5]} />
        <meshStandardMaterial color="#1a1a2e" metalness={0.9} roughness={0.1} emissive="#330033" />
      </mesh>
    </group>
  );
}
