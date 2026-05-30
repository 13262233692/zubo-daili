#!/bin/bash

# SurgiXR 构建脚本

set -e

echo "=========================================="
echo "      SurgiXR - 项目构建"
echo "=========================================="
echo ""

CYAN='\033[0;36m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

# 检查目录
if [ ! -f "Cargo.toml" ] || [ ! -f "package.json" ]; then
    echo -e "${RED}错误: 请在项目根目录运行此脚本${NC}"
    exit 1
fi

# 创建输出目录
mkdir -p dist

echo -e "${CYAN}正在构建 Rust 后端...${NC}"
cargo build --release
echo -e "${GREEN}Rust 构建完成${NC}"
echo ""

echo -e "${CYAN}正在复制 Rust 二进制文件...${NC}"
cp target/release/stream-broker dist/
cp target/release/mock-camera dist/
echo -e "${GREEN}二进制文件已复制到 dist/${NC}"
echo ""

echo -e "${CYAN}正在构建前端...${NC}"
npm run build
echo -e "${GREEN}前端构建完成${NC}"
echo ""

echo "=========================================="
echo -e "${GREEN}构建完成!${NC}"
echo "=========================================="
echo ""
echo -e "${CYAN}输出文件:${NC}"
echo -e "  dist/stream-broker    - 流代理服务"
echo -e "  dist/mock-camera      - 模拟相机"
echo -e "  dist/www/             - 前端静态文件"
echo ""
echo -e "${YELLOW}运行方式:${NC}"
echo -e "  1. ./dist/stream-broker --bind 0.0.0.0:8080 --multicast 239.255.0.1:5000 --session-id surg-001"
echo -e "  2. ./dist/mock-camera --multicast 239.255.0.1:5000 --scene surgery --fps 30"
echo -e "  3. 使用任意静态文件服务器提供 dist/www/"
echo ""
