

### 配置文件示例

```toml
[server]
host = "127.0.0.1"
port = 8080
static_dir = "web/static"

[streams]
# 在这里添加默认流配置

[mediakit]
enabled = true
auto_start = true
rtsp_port = 554
http_port = 8889

[performance]
monitoring_enabled = true
max_concurrent_streams = 10
max_total_bitrate = 104857600  # 100 Mbps
```

### 流配置参数

| 参数 | 说明 | 默认值 |
|------|------|--------|
| `video_path` | 视频文件路径 | 必填 |
| `rtsp_url` | RTSP 推流地址 | 必填 |
| `loop` | 是否循环播放 | true |
| `video_codec` | 视频编码器 | libx264 |
| `audio_codec` | 音频编码器 | aac |
| `bitrate` | 视频码率 | 2000k |
| `resolution` | 视频分辨率 | 原始分辨率 |
| `framerate` | 帧率 | 原始帧率 |
| `preset` | 编码预设 | medium |
| `tune` | 编码调优 | 无 |

## 使用界面

### 主界面布局

Web 界面包含以下主要部分：

1. **导航栏**: 快速访问各个功能模块
2. **文件管理**: 管理视频文件和推流配置
3. **推流控制**: 启动、停止和监控推流
4. **系统监控**: 查看系统性能和资源使用
5. **配置管理**: 修改应用设置

### 文件管理

#### 添加视频
1. 点击"添加视频"按钮
2. 选择视频文件
3. 配置推流参数：
   - RTSP 地址（自动生成或手动输入）
   - 编码参数
   - 循环设置

#### 视频信息
- 文件名、大小、时长
- 视频编码、分辨率、帧率
- 音频编码、采样率

#### 批量操作
- 支持批量添加视频
- 批量配置推流参数
- 批量启动/停止推流

### 推流控制

#### 推流状态
- **未开始**: 推流未启动
- **启动中**: 正在启动 FFmpeg 进程
- **运行中**: 正在推流
- **停止中**: 正在停止推流
- **已停止**: 推流已停止
- **错误**: 推流出现错误

#### 控制操作
- **开始推流**: 启动推流进程
- **停止推流**: 停止推流进程
- **重启推流**: 重新启动推流
- **编辑配置**: 修改推流参数
- **删除流**: 删除推流配置

## API 文档

### 基础信息

- **Base URL**: `http://localhost:8080/api`
- **Content-Type**: `application/json`
- **认证**: 暂不支持（本地使用）

### 端点列表

#### 系统信息
```http
GET /health          # 健康检查
GET /info            # 系统信息
GET /stats           # 性能统计
```

#### 流管理
```http
GET    /streams              # 获取所有流
GET    /streams/{id}         # 获取指定流
POST   /streams              # 创建新流
PUT    /streams/{id}         # 更新流配置
DELETE /streams/{id}         # 删除流
```

#### 流控制
```http
POST /streams/{id}/start     # 启动推流
POST /streams/{id}/stop      # 停止推流
POST /streams/{id}/restart   # 重启推流
GET  /streams/{id}/status    # 获取流状态
GET  /streams/{id}/logs      # 获取流日志
```

### API 示例

#### 创建流
```bash
curl -X POST http://localhost:8080/api/streams \
  -H "Content-Type: application/json" \
  -d '{
    "video_path": "/path/to/video.mp4",
    "rtsp_url": "rtsp://localhost:554/live/test",
    "loop": true,
    "video_codec": "libx264",
    "bitrate": "2000k"
  }'
```

#### 启动推流
```bash
curl -X POST http://localhost:8080/api/streams/test/start
```

#### 获取流状态
```bash
curl http://localhost:8080/api/streams/test/status
```

#### 停止推流
```bash
curl -X POST http://localhost:8080/api/streams/test/stop
```

### WebSocket 实时通信

连接地址: `ws://localhost:8080/ws`

#### 消息格式
```json
{
  "type": "stream_status_update",
  "data": {
    "stream_id": "test",
    "status": "running",
    "fps": 30.0,
    "bitrate": 2048000,
    "timestamp": "2024-01-01T12:00:00Z"
  }
}
```
### 调试模式

启用调试模式获取更详细的日志：

```bash
# 环境变量
export RUST_LOG=debug
export RUST_BACKTRACE=1

# 启动应用
rtsp-stream-tool
```