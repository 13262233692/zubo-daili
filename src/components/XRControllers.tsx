import { useRef, useState, useCallback } from 'react';
import { useFrame } from '@react-three/fiber';
import { XRController, Interactive } from '@react-three/xr';
import * as THREE from 'three';
import { useAppStore } from '@/store/useAppStore';

export function XRControllers() {
  const { addMarker, peerRole, peerId, displayName } = useAppStore();
  const [leftHover, setLeftHover] = useState(false);
  const [rightHover, setRightHover] = useState(false);
  const laserRef = useRef<THREE.Line>(null);
  const hitPointRef = useRef<THREE.Vector3>(new THREE.Vector3());

  useFrame(() => {
  });

  const handleSelect = useCallback((controller: 'left' | 'right', event: any) => {
    if (peerRole !== 'expert') return;
    
    const intersection = event.intersection;
    if (intersection) {
      addMarker({
        position: [intersection.point.x, intersection.point.y, intersection.point.z],
        color: controller === 'left' ? '#00ffff' : '#ff00ff',
        label: `${displayName || 'Expert'}`,
        creator: peerId || 'unknown',
      });
    }
  }, [peerRole, peerId, displayName, addMarker]);

  return (
    <group>
      <XRController hand="left">
        <Interactive
          onHover={() => setLeftHover(true)}
          onBlur={() => setLeftHover(false)}
          onSelect={(e) => handleSelect('left', e)}
        >
          <mesh>
            <boxGeometry args={[0.02, 0.02, 0.02]} />
            <meshBasicMaterial color={leftHover ? '#00ffff' : '#006666'} />
          </mesh>
        </Interactive>
      </XRController>
      
      <XRController hand="right">
        <Interactive
          onHover={() => setRightHover(true)}
          onBlur={() => setRightHover(false)}
          onSelect={(e) => handleSelect('right', e)}
        >
          <mesh>
            <boxGeometry args={[0.02, 0.02, 0.02]} />
            <meshBasicMaterial color={rightHover ? '#ff00ff' : '#660066'} />
          </mesh>
        </Interactive>
      </XRController>
    </group>
  );
}
