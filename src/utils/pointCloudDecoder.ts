import lz4 from 'lz4js';

export function decompressFrame(data: Uint8Array): Uint8Array {
  try {
    const size = new DataView(data.buffer).getUint32(0, true);
    const compressed = data.slice(4);
    const decompressed = new Uint8Array(size);
    
    lz4.decompressBlock(compressed, decompressed, 0, compressed.length, 0);
    
    return decompressed;
  } catch (e) {
    console.warn('Decompression failed, returning raw data:', e);
    return data.slice(4);
  }
}

export function isCompressed(data: Uint8Array): boolean {
  if (data.length < 4) return false;
  
  const size = new DataView(data.buffer).getUint32(0, true);
  
  if (size === 0 || size > 100_000_000) {
    return false;
  }
  
  return size <= data.length;
}

export function calculatePointBounds(positions: Float32Array): {
  min: [number, number, number];
  max: [number, number, number];
  center: [number, number, number];
} {
  let minX = Infinity, minY = Infinity, minZ = Infinity;
  let maxX = -Infinity, maxY = -Infinity, maxZ = -Infinity;
  
  for (let i = 0; i < positions.length; i += 3) {
    minX = Math.min(minX, positions[i]);
    minY = Math.min(minY, positions[i + 1]);
    minZ = Math.min(minZ, positions[i + 2]);
    maxX = Math.max(maxX, positions[i]);
    maxY = Math.max(maxY, positions[i + 1]);
    maxZ = Math.max(maxZ, positions[i + 2]);
  }
  
  return {
    min: [minX, minY, minZ],
    max: [maxX, maxY, maxZ],
    center: [
      (minX + maxX) / 2,
      (minY + maxY) / 2,
      (minZ + maxZ) / 2,
    ],
  };
}

export function downsamplePoints(
  positions: Float32Array,
  colors: Uint8Array,
  factor: number
): { positions: Float32Array; colors: Uint8Array } {
  if (factor <= 1) {
    return { positions, colors };
  }
  
  const newCount = Math.floor(positions.length / 3 / factor);
  const newPositions = new Float32Array(newCount * 3);
  const newColors = new Uint8Array(newCount * 3);
  
  for (let i = 0, j = 0; i < newCount; i++, j += factor) {
    const srcIdx = j * 3;
    const dstIdx = i * 3;
    
    newPositions[dstIdx] = positions[srcIdx];
    newPositions[dstIdx + 1] = positions[srcIdx + 1];
    newPositions[dstIdx + 2] = positions[srcIdx + 2];
    
    newColors[dstIdx] = colors[srcIdx];
    newColors[dstIdx + 1] = colors[srcIdx + 1];
    newColors[dstIdx + 2] = colors[srcIdx + 2];
  }
  
  return { positions: newPositions, colors: newColors };
}

export function applyColorCorrection(
  colors: Uint8Array,
  brightness: number = 1.0,
  contrast: number = 1.0,
  saturation: number = 1.0
): Uint8Array {
  const corrected = new Uint8Array(colors.length);
  
  for (let i = 0; i < colors.length; i += 3) {
    let r = colors[i];
    let g = colors[i + 1];
    let b = colors[i + 2];
    
    r = Math.min(255, Math.max(0, (r - 128) * contrast + 128 * brightness));
    g = Math.min(255, Math.max(0, (g - 128) * contrast + 128 * brightness));
    b = Math.min(255, Math.max(0, (b - 128) * contrast + 128 * brightness));
    
    if (saturation !== 1.0) {
      const gray = 0.299 * r + 0.587 * g + 0.114 * b;
      r = Math.min(255, Math.max(0, gray + (r - gray) * saturation));
      g = Math.min(255, Math.max(0, gray + (g - gray) * saturation));
      b = Math.min(255, Math.max(0, gray + (b - gray) * saturation));
    }
    
    corrected[i] = r;
    corrected[i + 1] = g;
    corrected[i + 2] = b;
  }
  
  return corrected;
}
