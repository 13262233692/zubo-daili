#!/bin/bash

# SurgiXR 启动脚本
# 启动所有服务：模拟相机、StreamBroker、前端

set -e

echo "=========================================="
echo "      SurgiXR - 远程手术协作平台"
echo "=========================================="
echo ""

# 颜色定义
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
CYAN='\033[0;36m'
NC='\033[0m'

# 检查是否在项目根目录
if [ ! -f "Cargo.toml" ] || [ ! -f "package.json" ]; then
    echo -e "${RED}错误: 请在项目根目录运行此脚本${NC}"
    exit 1
fi

# 清理函数
cleanup() {
    echo ""
    echo -e "${YELLOW}正在停止所有服务...${NC}"
    kill $MOCK_CAMERA_PID $BROKER_PID $FRONTEND_PID 2>/dev/null || true
    wait $MOCK_CAMERA_PID $BROKER_PID $FRONTEND_PID 2>/dev/null || true
    echo -e "${GREEN}所有服务已停止${NC}"
    exit 0
}

trap cleanup SIGINT SIGTERM EXIT

# 编译 Rust 项目
echo -e "${CYAN}正在编译 Rust 项目...${NC}"
cargo build --release
echo -e "${GREEN}Rust 编译完成${NC}"
echo ""

# 启动 StreamBroker
echo -e "${CYAN}正在启动 StreamBroker (端口: 8080)...${NC}"
cargo run --release --bin stream-broker -- \
    --bind 0.0.0.0:8080 \
    --multicast 239.255.0.1:5000 \
    --session-id surg-001 \
    --session-title "演示手术" &
BROKER_PID=$!
sleep 3

# 启动模拟相机
echo -e "${CYAN}正在启动模拟深度相机...${NC}"
cargo run --release --bin mock-camera -- \
    --multicast 239.255.0.1:5000 \
    --scene surgery \
    --fps 30 \
    --points 100000 &
MOCK_CAMERA_PID=$!
sleep 2

# 启动前端
echo -e "${CYAN}正在启动前端开发服务器 (端口: 5173)...${NC}"
npm run dev &
FRONTEND_PID=$!

echo ""
echo "=========================================="
echo -e "${GREEN}所有服务已启动!${NC}"
echo "=========================================="
echo ""
echo -e "${CYAN}服务列表:${NC}"
echo -e "  ${GREEN}●${NC} StreamBroker:   http://localhost:8080"
echo -e "  ${GREEN}●${NC} 指标面板:     http://localhost:8080/metrics"
echo -e "  ${GREEN}●${NC} 模拟相机:      组播 239.255.0.1:5000"
echo -e "  ${GREEN}●${NC} 前端界面:      http://localhost:5173"
echo ""
echo -e "${YELLOW}按 Ctrl+C 停止所有服务${NC}"
echo ""

# 等待所有进程
wait $MOCK_CAMERA_PID $BROKER_PID $FRONTEND_PID
