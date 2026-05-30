import { useCallback, useState } from 'react';
import { useAppStore } from '@/store/useAppStore';
import { useWebXR } from '@/hooks/useWebXR';
import { useNavigate } from 'react-router-dom';
import { motion, AnimatePresence } from 'framer-motion';
import { Cpu, Users, Wifi, MonitorSpeaker, Radio, Box, Maximize2, Circle, Sliders, Menu, X, ArrowLeft, Palette, Ruler } from 'lucide-react';

export function HUD() {
  const {
    session,
    isConnected,
    streamStats,
    streamQuality,
    peerRole,
    peers,
    renderState,
    isPaused,
    setPaused,
    setStreamQuality,
    setRenderState,
    disconnect,
    clearMarkers,
    clearMeasurements,
    reset,
  } = useAppStore();
  
  const { toggleXR, isSupported, isImmersive, isEntering, error: xrError } = useWebXR();
  const navigate = useNavigate();
  const [menuOpen, setMenuOpen] = useState(false);
  const [markersMenuOpen, setMarkersMenuOpen] = useState(false);
  const [qualityMenuOpen, setQualityMenuOpen] = useState(false);

  const handleDisconnect = useCallback(() => {
    disconnect();
    reset();
    navigate('/');
  }, [disconnect, reset, navigate]);

  const qualityOptions = [
    { value: 'low', label: '低画质', desc: '流畅优先' },
    { value: 'medium', label: '平衡', desc: '画质与流畅平衡' },
    { value: 'high', label: '高画质', desc: '最高细节' },
  ];

  return (
    <div className="fixed inset-0 pointer-events-none z-50">
      <div className="absolute top-0 left-0 right-0 p-4 pointer-events-auto">
        <div className="flex items-start justify-between">
          <div className="flex items-center gap-4">
            <motion.button
              whileHover={{ scale: 1.05 }}
              whileTap={{ scale: 0.95 }}
              onClick={handleDisconnect}
              className="flex items-center gap-2 px-4 py-2 bg-[#1a1a2e]/90 backdrop-blur-md border border-[#00ffff]/30 rounded-lg text-white hover:border-[#00ffff] transition-colors"
            >
              <ArrowLeft size={16} />
              <span>退出</span>
            </motion.button>

            {session && (
              <div className="bg-[#1a1a2e]/90 backdrop-blur-md border border-[#00ffff]/30 rounded-lg px-4 py-2">
                <h2 className="text-white font-bold">{session.title}</h2>
                <div className="flex items-center gap-2 text-xs text-[#00ffff]">
                  <span className={`w-2 h-2 rounded-full ${session.status === 'live' ? 'bg-green-500 animate-pulse' : 'bg-yellow-500'}`} />
                  <span>{session.status === 'live' ? '直播中' : '等待中'}</span>
                </div>
              </div>
            )}
          </div>

          <div className="flex items-center gap-3">
            <div className="bg-[#1a1a2e]/90 backdrop-blur-md border border-[#00ffff]/30 rounded-lg p-3 min-w-[140px]">
              <div className="flex items-center gap-2 text-[#00ffff] text-xs mb-2">
                <Wifi size={14} />
                <span>连接状态</span>
              </div>
              <div className={`text-sm font-bold ${isConnected ? 'text-green-400' : 'text-red-400'}`}>
                {isConnected ? '已连接' : '未连接'}
              </div>
            </div>

            <div className="bg-[#1a1a2e]/90 backdrop-blur-md border border-[#00ffff]/30 rounded-lg p-3 min-w-[140px]">
              <div className="flex items-center gap-2 text-[#00ffff] text-xs mb-2">
                <Radio size={14} />
                <span>帧率 / 码率</span>
              </div>
              <div className="text-white text-sm font-bold">
                {streamStats.fps} FPS / {Math.round(streamStats.bitrate / 1000)} Mbps
              </div>
              <div className="text-[#888] text-xs">
                {streamStats.pointCount.toLocaleString()} 点
              </div>
            </div>

            <div className="bg-[#1a1a2e]/90 backdrop-blur-md border border-[#00ffff]/30 rounded-lg p-3 min-w-[140px]">
              <div className="flex items-center gap-2 text-[#00ffff] text-xs mb-2">
                <Users size={14} />
                <span>在线用户</span>
              </div>
              <div className="text-white text-sm font-bold">{peers.length}</div>
            </div>
          </div>
        </div>
      </div>

      <div className="absolute bottom-0 left-0 right-0 p-4 pointer-events-auto">
        <div className="flex items-center justify-center gap-3">
          <motion.button
            whileHover={{ scale: 1.05 }}
            whileTap={{ scale: 0.95 }}
            onClick={() => setPaused(!isPaused)}
            className={`flex items-center gap-2 px-4 py-3 rounded-lg transition-colors ${
              isPaused 
                ? 'bg-green-500/20 border-green-500 text-green-400' 
                : 'bg-yellow-500/20 border-yellow-500 text-yellow-400'
            } border backdrop-blur-md`}
          >
            <Circle size={16} />
            <span>{isPaused ? '继续' : '暂停'}</span>
          </motion.button>

          <AnimatePresence>
            {qualityMenuOpen && (
              <motion.div
                initial={{ opacity: 0, y: 20 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: 20 }}
                className="absolute bottom-24 bg-[#1a1a2e]/95 backdrop-blur-md border border-[#00ffff]/30 rounded-lg p-2 min-w-[180px]"
              >
                {qualityOptions.map((opt) => (
                  <button
                    key={opt.value}
                    onClick={() => {
                      setStreamQuality(opt.value as any);
                      setQualityMenuOpen(false);
                    }}
                    className={`w-full text-left px-3 py-2 rounded-md transition-colors ${
                      streamQuality === opt.value 
                        ? 'bg-[#00ffff]/20 text-[#00ffff]' 
                        : 'text-white hover:bg-white/10'
                    }`}
                  >
                    <div className="font-medium">{opt.label}</div>
                    <div className="text-xs text-[#888]">{opt.desc}</div>
                  </button>
                ))}
              </motion.div>
            )}
          </AnimatePresence>

          <motion.button
            whileHover={{ scale: 1.05 }}
            whileTap={{ scale: 0.95 }}
            onClick={() => setQualityMenuOpen(!qualityMenuOpen)}
            className="flex items-center gap-2 px-4 py-3 bg-[#1a1a2e]/90 backdrop-blur-md border border-[#00ffff]/30 rounded-lg text-white hover:border-[#00ffff] transition-colors"
          >
            <Sliders size={16} />
            <span>画质: {qualityOptions.find(q => q.value === streamQuality)?.label}</span>
          </motion.button>

          <AnimatePresence>
            {markersMenuOpen && (
              <motion.div
                initial={{ opacity: 0, y: 20 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: 20 }}
                className="absolute bottom-24 bg-[#1a1a2e]/95 backdrop-blur-md border border-[#00ffff]/30 rounded-lg p-2 min-w-[180px]"
              >
                <button
                  onClick={() => {
                    setRenderState({ boundingBox: !renderState.boundingBox });
                  }}
                  className={`w-full text-left px-3 py-2 rounded-md transition-colors flex items-center gap-2 ${
                    renderState.boundingBox 
                      ? 'bg-[#00ffff]/20 text-[#00ffff]' 
                      : 'text-white hover:bg-white/10'
                  }`}
                >
                  <Box size={14} />
                  <span>边界框</span>
                </button>
                <button
                  onClick={clearMarkers}
                  className="w-full text-left px-3 py-2 rounded-md transition-colors flex items-center gap-2 text-white hover:bg-white/10"
                >
                  <Palette size={14} />
                  <span>清除标记</span>
                </button>
                <button
                  onClick={clearMeasurements}
                  className="w-full text-left px-3 py-2 rounded-md transition-colors flex items-center gap-2 text-white hover:bg-white/10"
                >
                  <Ruler size={14} />
                  <span>清除测量</span>
                </button>
              </motion.div>
            )}
          </AnimatePresence>

          <motion.button
            whileHover={{ scale: 1.05 }}
            whileTap={{ scale: 0.95 }}
            onClick={() => setMarkersMenuOpen(!markersMenuOpen)}
            className="flex items-center gap-2 px-4 py-3 bg-[#1a1a2e]/90 backdrop-blur-md border border-[#00ffff]/30 rounded-lg text-white hover:border-[#00ffff] transition-colors"
          >
            <Menu size={16} />
            <span>显示设置</span>
          </motion.button>

          {isSupported && (
            <motion.button
              whileHover={{ scale: 1.05 }}
              whileTap={{ scale: 0.95 }}
              onClick={toggleXR}
              disabled={isEntering}
              className={`flex items-center gap-2 px-4 py-3 rounded-lg transition-colors ${
                isImmersive 
                  ? 'bg-[#ff00ff]/20 border-[#ff00ff] text-[#ff00ff]' 
                  : 'bg-[#1a1a2e]/90 border-[#00ffff]/30 text-white hover:border-[#00ffff]'
              } border backdrop-blur-md`}
            >
              <Maximize2 size={16} />
              <span>{isEntering ? '进入中...' : isImmersive ? '退出 VR' : '进入 VR'}</span>
            </motion.button>
          )}

          <AnimatePresence>
            {menuOpen && (
              <motion.div
                initial={{ opacity: 0, y: 20 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: 20 }}
                className="absolute bottom-24 right-4 bg-[#1a1a2e]/95 backdrop-blur-md border border-[#00ffff]/30 rounded-lg p-2 min-w-[200px]"
              >
                <button
                  onClick={() => setRenderState({ colorCorrection: !renderState.colorCorrection })}
                  className={`w-full text-left px-3 py-2 rounded-md transition-colors flex items-center gap-2 ${
                    renderState.colorCorrection 
                      ? 'bg-[#00ffff]/20 text-[#00ffff]' 
                      : 'text-white hover:bg-white/10'
                  }`}
                >
                  <Palette size={14} />
                  <span>色彩校正</span>
                </button>
                <div className="px-3 py-2">
                  <label className="text-xs text-[#00ffff] block mb-1">点大小</label>
                  <input
                    type="range"
                    min="0.001"
                    max="0.01"
                    step="0.0005"
                    value={renderState.pointSize}
                    onChange={(e) => setRenderState({ pointSize: parseFloat(e.target.value) })}
                    className="w-full accent-[#00ffff]"
                  />
                  <div className="text-xs text-[#888] mt-1">{renderState.pointSize.toFixed(4)}</div>
                </div>
                <div className="px-3 py-2">
                  <label className="text-xs text-[#00ffff] block mb-1">下采样</label>
                  <select
                    value={renderState.downsampleFactor}
                    onChange={(e) => setRenderState({ downsampleFactor: parseInt(e.target.value) })}
                    className="w-full bg-[#0f0f1a] border border-[#00ffff]/30 rounded px-2 py-1 text-white text-sm"
                  >
                    <option value="1">无</option>
                    <option value="2">1/2</option>
                    <option value="4">1/4</option>
                    <option value="8">1/8</option>
                  </select>
                </div>
              </motion.div>
            )}
          </AnimatePresence>

          <motion.button
            whileHover={{ scale: 1.05 }}
            whileTap={{ scale: 0.95 }}
            onClick={() => setMenuOpen(!menuOpen)}
            className="flex items-center gap-2 px-4 py-3 bg-[#1a1a2e]/90 backdrop-blur-md border border-[#00ffff]/30 rounded-lg text-white hover:border-[#00ffff] transition-colors"
          >
            {menuOpen ? <X size={16} /> : <Sliders size={16} />}
            <span>设置</span>
          </motion.button>
        </div>
      </div>

      {peerRole && (
        <div className="absolute left-4 top-1/2 -translate-y-1/2 pointer-events-auto">
          <div className="bg-[#1a1a2e]/90 backdrop-blur-md border border-[#ff00ff]/30 rounded-lg p-3">
            <div className="text-[#ff00ff] text-xs mb-2">当前角色</div>
            <div className="text-white font-bold flex items-center gap-2">
              {peerRole === 'expert' ? (
                <>
                  <Cpu size={16} />
                  <span>专家</span>
                </>
              ) : (
                <>
                  <MonitorSpeaker size={16} />
                  <span>观摩者</span>
                </>
              )}
            </div>
            {peers.length > 0 && (
              <div className="mt-3 pt-3 border-t border-white/10">
                <div className="text-xs text-[#888] mb-2">在线专家</div>
                {peers.filter(p => p.role === 'expert').map(p => (
                  <div key={p.id} className="flex items-center gap-2 text-sm text-white mb-1">
                    <span className={`w-2 h-2 rounded-full ${p.connected ? 'bg-green-500' : 'bg-gray-500'}`} />
                    <span>{p.display_name}</span>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      )}

      {xrError && (
        <div className="absolute top-20 left-1/2 -translate-x-1/2 bg-red-500/90 backdrop-blur-md text-white px-4 py-2 rounded-lg text-sm">
          {xrError}
        </div>
      )}
    </div>
  );
}
