import { useState, useCallback, useEffect } from 'react';
import { motion } from 'framer-motion';
import { useNavigate } from 'react-router-dom';
import { Cpu, Users, Clock, ChevronRight, Eye, UserCheck, AlertCircle, Loader2 } from 'lucide-react';
import { useAppStore } from '@/store/useAppStore';
import type { SessionInfo, PeerRole } from '@/types';

const MOCK_SESSIONS: SessionInfo[] = [
  {
    id: 'surg-001',
    title: '心脏瓣膜置换手术 - 主刀: 张主任',
    status: 'live',
    peer_count: 8,
    current_fps: 30,
    latest_frame_number: 15420,
    buffer_size: 60,
    created_at: Date.now() - 3600000,
  },
  {
    id: 'surg-002',
    title: '神经外科 - 脑肿瘤切除术',
    status: 'live',
    peer_count: 12,
    current_fps: 28,
    latest_frame_number: 8934,
    buffer_size: 55,
    created_at: Date.now() - 1800000,
  },
  {
    id: 'surg-003',
    title: '腹腔镜胆囊切除术 - 教学演示',
    status: 'waiting',
    peer_count: 3,
    current_fps: 0,
    latest_frame_number: 0,
    buffer_size: 0,
    created_at: Date.now() - 600000,
  },
];

export function LobbyPage() {
  const navigate = useNavigate();
  const { setDisplayName, displayName, setPeerRole, setSession } = useAppStore();
  const [role, setRole] = useState<PeerRole>('viewer');
  const [selectedSession, setSelectedSession] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [sessions, setSessions] = useState<SessionInfo[]>(MOCK_SESSIONS);

  useEffect(() => {
    const interval = setInterval(() => {
      setSessions(prev => prev.map(s => {
        if (s.status === 'live') {
          return {
            ...s,
            current_fps: 28 + Math.floor(Math.random() * 5),
            latest_frame_number: s.latest_frame_number + 30,
          };
        }
        return s;
      }));
    }, 1000);

    return () => clearInterval(interval);
  }, []);

  const handleJoin = useCallback(async () => {
    if (!selectedSession) {
      setError('请选择一个手术会话');
      return;
    }
    
    if (!displayName.trim()) {
      setError('请输入您的姓名');
      return;
    }

    setLoading(true);
    setError(null);

    try {
      const session = sessions.find(s => s.id === selectedSession);
      if (session) {
        setSession(session);
        setPeerRole(role);
        navigate(`/session/${selectedSession}`);
      }
    } catch (e) {
      setError('加入会话失败，请重试');
    } finally {
      setLoading(false);
    }
  }, [selectedSession, displayName, sessions, role, setSession, setPeerRole, navigate]);

  const formatDuration = (ms: number) => {
    const hours = Math.floor(ms / 3600000);
    const minutes = Math.floor((ms % 3600000) / 60000);
    if (hours > 0) {
      return `${hours}小时${minutes}分钟`;
    }
    return `${minutes}分钟`;
  };

  return (
    <div className="min-h-screen bg-gradient-to-br from-[#0f0f1a] via-[#1a1a2e] to-[#16213e] overflow-hidden">
      <div className="absolute inset-0 overflow-hidden pointer-events-none">
        <div className="absolute top-0 left-0 w-[500px] h-[500px] bg-[#00ffff]/5 rounded-full blur-[120px] -translate-x-1/2 -translate-y-1/2" />
        <div className="absolute bottom-0 right-0 w-[600px] h-[600px] bg-[#ff00ff]/5 rounded-full blur-[150px] translate-x-1/3 translate-y-1/3" />
        <div className="absolute inset-0 opacity-[0.03]" style={{
          backgroundImage: 'linear-gradient(#00ffff 1px, transparent 1px), linear-gradient(90deg, #00ffff 1px, transparent 1px)',
          backgroundSize: '50px 50px'
        }} />
      </div>

      <div className="relative z-10 max-w-7xl mx-auto px-6 py-12">
        <motion.div
          initial={{ opacity: 0, y: 20 }}
          animate={{ opacity: 1, y: 0 }}
          className="text-center mb-16"
        >
          <div className="flex items-center justify-center gap-3 mb-6">
            <div className="w-16 h-16 rounded-2xl bg-gradient-to-br from-[#00ffff] to-[#ff00ff] flex items-center justify-center shadow-lg shadow-[#00ffff]/20">
              <Cpu size={32} className="text-white" />
            </div>
          </div>
          <h1 className="text-5xl font-bold text-white mb-4">
            SurgiXR <span className="text-transparent bg-clip-text bg-gradient-to-r from-[#00ffff] to-[#ff00ff]">远程手术协作平台</span>
          </h1>
          <p className="text-xl text-[#888] max-w-2xl mx-auto">
            通过 WebXR 与实时点云技术，让全球医学专家身临其境地参与远程手术指导
          </p>
        </motion.div>

        <div className="grid grid-cols-1 lg:grid-cols-3 gap-8">
          <motion.div
            initial={{ opacity: 0, x: -20 }}
            animate={{ opacity: 1, x: 0 }}
            transition={{ delay: 0.1 }}
            className="lg:col-span-2"
          >
            <div className="bg-[#1a1a2e]/80 backdrop-blur-xl border border-[#00ffff]/20 rounded-2xl p-6">
              <h2 className="text-2xl font-bold text-white mb-6 flex items-center gap-2">
                <Users className="text-[#00ffff]" size={24} />
                直播中的手术
              </h2>

              <div className="space-y-4">
                {sessions.map((session, index) => (
                  <motion.div
                    key={session.id}
                    initial={{ opacity: 0, y: 20 }}
                    animate={{ opacity: 1, y: 0 }}
                    transition={{ delay: 0.1 + index * 0.1 }}
                    onClick={() => setSelectedSession(session.id)}
                    className={`p-5 rounded-xl border-2 cursor-pointer transition-all ${
                      selectedSession === session.id
                        ? 'border-[#00ffff] bg-[#00ffff]/10 shadow-lg shadow-[#00ffff]/10'
                        : 'border-white/10 bg-[#0f0f1a]/50 hover:border-white/30 hover:bg-white/5'
                    }`}
                  >
                    <div className="flex items-start justify-between">
                      <div className="flex-1">
                        <h3 className="text-lg font-bold text-white mb-2">{session.title}</h3>
                        <div className="flex items-center gap-4 text-sm">
                          <span className={`flex items-center gap-1.5 ${
                            session.status === 'live' ? 'text-green-400' : 'text-yellow-400'
                          }`}>
                            <span className={`w-2 h-2 rounded-full ${
                              session.status === 'live' ? 'bg-green-500 animate-pulse' : 'bg-yellow-500'
                            }`} />
                            {session.status === 'live' ? '直播中' : '即将开始'}
                          </span>
                          <span className="text-[#888] flex items-center gap-1.5">
                            <Users size={14} />
                            {session.peer_count} 人在线
                          </span>
                          <span className="text-[#888] flex items-center gap-1.5">
                            <Clock size={14} />
                            {formatDuration(Date.now() - session.created_at)}
                          </span>
                        </div>
                        {session.status === 'live' && (
                          <div className="flex items-center gap-6 mt-3 text-xs text-[#888]">
                            <span>{session.current_fps} FPS</span>
                            <span>{session.latest_frame_number.toLocaleString()} 帧</span>
                            <span>缓冲 {session.buffer_size} 帧</span>
                          </div>
                        )}
                      </div>
                      <ChevronRight className={`text-2xl transition-colors ${
                        selectedSession === session.id ? 'text-[#00ffff]' : 'text-[#666]'
                      }`} />
                    </div>
                  </motion.div>
                ))}
              </div>
            </div>
          </motion.div>

          <motion.div
            initial={{ opacity: 0, x: 20 }}
            animate={{ opacity: 1, x: 0 }}
            transition={{ delay: 0.2 }}
            className="space-y-6"
          >
            <div className="bg-[#1a1a2e]/80 backdrop-blur-xl border border-[#ff00ff]/20 rounded-2xl p-6">
              <h2 className="text-xl font-bold text-white mb-6">加入设置</h2>

              {error && (
                <div className="mb-4 p-3 bg-red-500/20 border border-red-500/50 rounded-lg flex items-center gap-2 text-red-400 text-sm">
                  <AlertCircle size={16} />
                  {error}
                </div>
              )}

              <div className="mb-5">
                <label className="block text-[#00ffff] text-sm mb-2">您的姓名</label>
                <input
                  type="text"
                  value={displayName}
                  onChange={(e) => setDisplayName(e.target.value)}
                  placeholder="请输入您的姓名"
                  className="w-full px-4 py-3 bg-[#0f0f1a] border border-white/10 rounded-lg text-white placeholder-[#666] focus:border-[#00ffff] focus:outline-none transition-colors"
                />
              </div>

              <div className="mb-6">
                <label className="block text-[#00ffff] text-sm mb-2">身份</label>
                <div className="grid grid-cols-2 gap-3">
                  <button
                    onClick={() => setRole('viewer')}
                    className={`p-4 rounded-xl border-2 transition-all ${
                      role === 'viewer'
                        ? 'border-[#00ffff] bg-[#00ffff]/10 text-[#00ffff]'
                        : 'border-white/10 text-white hover:border-white/30'
                    }`}
                  >
                    <Eye size={24} className="mx-auto mb-2" />
                    <div className="font-bold">观摩者</div>
                    <div className="text-xs opacity-70">观看手术</div>
                  </button>
                  <button
                    onClick={() => setRole('expert')}
                    className={`p-4 rounded-xl border-2 transition-all ${
                      role === 'expert'
                        ? 'border-[#ff00ff] bg-[#ff00ff]/10 text-[#ff00ff]'
                        : 'border-white/10 text-white hover:border-white/30'
                    }`}
                  >
                    <UserCheck size={24} className="mx-auto mb-2" />
                    <div className="font-bold">专家</div>
                    <div className="text-xs opacity-70">指导标记</div>
                  </button>
                </div>
              </div>

              <motion.button
                whileHover={{ scale: 1.02 }}
                whileTap={{ scale: 0.98 }}
                onClick={handleJoin}
                disabled={loading || !selectedSession}
                className="w-full py-4 bg-gradient-to-r from-[#00ffff] to-[#ff00ff] text-white font-bold rounded-xl hover:opacity-90 transition-opacity disabled:opacity-50 disabled:cursor-not-allowed flex items-center justify-center gap-2"
              >
                {loading ? (
                  <>
                    <Loader2 size={20} className="animate-spin" />
                    加入中...
                  </>
                ) : (
                  <>
                    加入手术会话
                    <ChevronRight size={20} />
                  </>
                )}
              </motion.button>
            </div>

            <div className="bg-[#1a1a2e]/80 backdrop-blur-xl border border-white/10 rounded-2xl p-6">
              <h3 className="text-lg font-bold text-white mb-4">系统状态</h3>
              <div className="space-y-3 text-sm">
                <div className="flex justify-between">
                  <span className="text-[#888]">服务器状态</span>
                  <span className="text-green-400">在线</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-[#888]">信令服务器</span>
                  <span className="text-green-400">正常</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-[#888]">组播接收</span>
                  <span className="text-green-400">活跃</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-[#888]">延迟</span>
                  <span className="text-white">~45ms</span>
                </div>
              </div>
            </div>
          </motion.div>
        </div>
      </div>
    </div>
  );
}
