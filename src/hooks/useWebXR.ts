import { useCallback, useEffect, useRef } from 'react';
import * as THREE from 'three';
import { useThree } from '@react-three/fiber';
import { useAppStore } from '@/store/useAppStore';

export function useWebXR() {
  const { gl, scene, camera } = useThree();
  const { setXRState, xrState } = useAppStore();
  const sessionRef = useRef<XRSession | null>(null);
  const referenceSpaceRef = useRef<XRReferenceSpace | null>(null);

  useEffect(() => {
    if (navigator.xr) {
      navigator.xr.isSessionSupported('immersive-vr')
        .then((supported) => {
          setXRState({ isSupported: supported });
        })
        .catch(() => {
          setXRState({ isSupported: false });
        });
    } else {
      setXRState({ isSupported: false });
    }
  }, [setXRState]);

  const enterXR = useCallback(async () => {
    if (!navigator.xr || !xrState.isSupported) {
      setXRState({ error: 'WebXR is not supported on this device' });
      return;
    }

    try {
      setXRState({ isEntering: true, error: null });

      const session = await navigator.xr.requestSession('immersive-vr', {
        requiredFeatures: ['local-floor'],
        optionalFeatures: ['bounded-floor', 'hand-tracking'],
      });

      sessionRef.current = session;

      session.addEventListener('end', () => {
        setXRState({
          isImmersive: false,
          session: null,
          referenceSpace: null,
        });
        gl.xr.setSession(null as any);
        sessionRef.current = null;
        referenceSpaceRef.current = null;
      });

      const referenceSpace = await session.requestReferenceSpace('local-floor');
      referenceSpaceRef.current = referenceSpace;

      gl.xr.setSession(session);
      gl.xr.setReferenceSpaceType('local-floor');

      setXRState({
        isImmersive: true,
        isEntering: false,
        session,
        referenceSpace,
      });

    } catch (e) {
      console.error('Failed to enter XR:', e);
      setXRState({
        error: 'Failed to enter VR mode. Make sure your headset is connected.',
        isEntering: false,
      });
    }
  }, [xrState.isSupported, setXRState, gl]);

  const exitXR = useCallback(async () => {
    if (sessionRef.current) {
      await sessionRef.current.end();
    }
  }, []);

  const toggleXR = useCallback(async () => {
    if (xrState.isImmersive) {
      await exitXR();
    } else {
      await enterXR();
    }
  }, [xrState.isImmersive, enterXR, exitXR]);

  return {
    enterXR,
    exitXR,
    toggleXR,
    isSupported: xrState.isSupported,
    isImmersive: xrState.isImmersive,
    isEntering: xrState.isEntering,
    error: xrState.error,
  };
}
