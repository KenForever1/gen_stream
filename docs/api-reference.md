# RTSP Stream Tool API 参考文档

## 概述

RTSP Stream Tool 提供了完整的 RESTful API，支持流管理、系统监控和实时通信。本文档详细描述了所有可用的 API 端点、请求格式和响应结构。

## 基础信息

- **Base URL**: `http://localhost:8080/api`
- **API 版本**: v1
- **Content-Type**: `application/json`
- **字符编码**: UTF-8

## 通用响应格式

### 成功响应

```json
{
  "success": true,
  "data": { ... },
  "message": "操作成功"
}
```

### 错误响应

```json
{
  "success": false,
  "error": {
    "code": "ERROR_CODE",
    "message": "错误描述",
    "details": "详细错误信息"
  }
}
```

### HTTP 状态码

| 状态码 | 说明 |
|--------|------|
| 200 | 请求成功 |
| 201 | 资源创建成功 |
| 400 | 请求参数错误 |
| 404 | 资源不存在 |
| 500 | 服务器内部错误 |

## 系统信息 API

### 健康检查

检查 API 服务是否正常运行。

**端点**: `GET /health`

**响应**:
```json
{
  "success": true,
  "data": {
    "status": "healthy",
    "timestamp": "2024-01-01T12:00:00Z",
    "uptime": 3600
  }
}
```

### 系统信息

获取系统和应用信息。

**端点**: `GET /info`

**响应**:
```json
{
  "success": true,
  "data": {
    "version": "1.0.0",
    "build": "20240101-1200",
    "platform": "linux",
    "architecture": "x86_64",
    "ffmpeg_version": "4.4.0",
    "mediakit_version": "1.0.0"
  }
}
```

### 性能统计

获取系统性能统计信息。

**端点**: `GET /stats`

**响应**:
```json
{
  "success": true,
  "data": {
    "system": {
      "cpu_usage": 45.2,
      "memory_usage": 2147483648,
      "memory_total": 8589934592,
      "disk_usage": 1073741824,
      "disk_total": 107374182400
    },
    "streams": {
      "total": 5,
      "active": 3,
      "total_bitrate": 62914560,
      "average_fps": 29.5
    },
    "performance": {
      "uptime": 86400,
      "requests_total": 1250,
      "errors_total": 12
    }
  }
}
```

## 流管理 API

### 获取所有流

获取所有已配置的流信息。

**端点**: `GET /streams`

**查询参数**:
- `status` (可选): 按状态过滤 (`running`, `stopped`, `error`)
- `limit` (可选): 限制返回数量
- `offset` (可选): 偏移量

**响应**:
```json
{
  "success": true,
  "data": {
    "streams": [
      {
        "id": "stream1",
        "video_path": "/path/to/video1.mp4",
        "rtsp_url": "rtsp://localhost:554/live/stream1",
        "status": "running",
        "config": {
          "loop": true,
          "video_codec": "libx264",
          "audio_codec": "aac",
          "bitrate": "2000k",
          "resolution": "1920x1080",
          "framerate": 30
        },
        "runtime": {
          "started_at": "2024-01-01T12:00:00Z",
          "duration": 3600,
          "frames_encoded": 108000,
          "frames_dropped": 5,
          "current_fps": 29.8,
          "current_bitrate": 2048000
        }
      }
    ],
    "total": 1,
    "filtered": 1
  }
}
```

### 获取指定流

获取指定 ID 的流详细信息。

**端点**: `GET /streams/{id}`

**路径参数**:
- `id`: 流 ID

**响应**:
```json
{
  "success": true,
  "data": {
    "id": "stream1",
    "video_path": "/path/to/video1.mp4",
    "rtsp_url": "rtsp://localhost:554/live/stream1",
    "status": "running",
    "config": {
      "loop": true,
      "video_codec": "libx264",
      "audio_codec": "aac",
      "bitrate": "2000k",
      "resolution": "1920x1080",
      "framerate": 30,
      "preset": "medium",
      "tune": "zerolatency"
    },
    "runtime": {
      "started_at": "2024-01-01T12:00:00Z",
      "duration": 3600,
      "frames_encoded": 108000,
      "frames_dropped": 5,
      "current_fps": 29.8,
      "current_bitrate": 2048000,
      "queue_size": 25,
      "buffer_size": 1048576
    }
  }
}
```

### 创建流

创建新的流配置。

**端点**: `POST /streams`

**请求体**:
```json
{
  "id": "stream1",
  "video_path": "/path/to/video1.mp4",
  "rtsp_url": "rtsp://localhost:554/live/stream1",
  "loop": true,
  "video_codec": "libx264",
  "audio_codec": "aac",
  "bitrate": "2000k",
  "resolution": "1920x1080",
  "framerate": 30,
  "preset": "medium",
  "tune": "zerolatency"
}
```

**字段说明**:
- `id` (可选): 流 ID，不提供则自动生成
- `video_path` (必需): 视频文件路径
- `rtsp_url` (必需): RTSP 推流地址
- `loop` (可选): 是否循环播放，默认 `true`
- `video_codec` (可选): 视频编码器，默认 `libx264`
- `audio_codec` (可选): 音频编码器，默认 `aac`
- `bitrate` (可选): 视频码率，默认 `2000k`
- `resolution` (可选): 视频分辨率，默认为原始分辨率
- `framerate` (可选): 帧率，默认为原始帧率
- `preset` (可选): 编码预设，默认 `medium`
- `tune` (可选): 编码调优，默认无

**响应**:
```json
{
  "success": true,
  "data": {
    "id": "stream1",
    "video_path": "/path/to/video1.mp4",
    "rtsp_url": "rtsp://localhost:554/live/stream1",
    "status": "stopped",
    "config": {
      "loop": true,
      "video_codec": "libx264",
      "audio_codec": "aac",
      "bitrate": "2000k",
      "resolution": "1920x1080",
      "framerate": 30,
      "preset": "medium",
      "tune": "zerolatency"
    }
  },
  "message": "流创建成功"
}
```

### 更新流

更新现有流的配置。

**端点**: `PUT /streams/{id}`

**路径参数**:
- `id`: 流 ID

**请求体**: 与创建流相同的字段，所有字段都是可选的

**响应**:
```json
{
  "success": true,
  "data": {
    "id": "stream1",
    "video_path": "/path/to/video1.mp4",
    "rtsp_url": "rtsp://localhost:554/live/stream1",
    "status": "stopped",
    "config": {
      "loop": true,
      "video_codec": "libx264",
      "audio_codec": "aac",
      "bitrate": "2500k",
      "resolution": "1920x1080",
      "framerate": 30,
      "preset": "medium",
      "tune": "zerolatency"
    }
  },
  "message": "流更新成功"
}
```

### 删除流

删除指定的流配置。

**端点**: `DELETE /streams/{id}`

**路径参数**:
- `id`: 流 ID

**响应**:
```json
{
  "success": true,
  "message": "流删除成功"
}
```

## 流控制 API

### 启动推流

启动指定流的推流。

**端点**: `POST /streams/{id}/start`

**路径参数**:
- `id`: 流 ID

**查询参数**:
- `force` (可选): 是否强制重启，默认 `false`

**响应**:
```json
{
  "success": true,
  "data": {
    "stream_id": "stream1",
    "status": "starting",
    "process_id": 12345,
    "started_at": "2024-01-01T12:00:00Z"
  },
  "message": "推流启动成功"
}
```

### 停止推流

停止指定流的推流。

**端点**: `POST /streams/{id}/stop`

**路径参数**:
- `id`: 流 ID

**查询参数**:
- `force` (可选): 是否强制停止，默认 `false`

**响应**:
```json
{
  "success": true,
  "data": {
    "stream_id": "stream1",
    "status": "stopped",
    "stopped_at": "2024-01-01T13:00:00Z",
    "duration": 3600
  },
  "message": "推流停止成功"
}
```

### 重启推流

重启指定流的推流。

**端点**: `POST /streams/{id}/restart`

**路径参数**:
- `id`: 流 ID

**查询参数**:
- `force` (可选): 是否强制重启，默认 `false`

**响应**:
```json
{
  "success": true,
  "data": {
    "stream_id": "stream1",
    "status": "restarting",
    "process_id": 12346,
    "restarted_at": "2024-01-01T13:00:00Z"
  },
  "message": "推流重启成功"
}
```

### 获取流状态

获取指定流的实时状态。

**端点**: `GET /streams/{id}/status`

**路径参数**:
- `id`: 流 ID

**响应**:
```json
{
  "success": true,
  "data": {
    "stream_id": "stream1",
    "status": "running",
    "process_id": 12345,
    "started_at": "2024-01-01T12:00:00Z",
    "duration": 3600,
    "performance": {
      "current_fps": 29.8,
      "target_fps": 30.0,
      "current_bitrate": 2048000,
      "target_bitrate": 2097152,
      "frames_encoded": 108000,
      "frames_dropped": 5,
      "drop_rate": 0.0046,
      "encoding_time": 0.033,
      "queue_size": 25,
      "buffer_size": 1048576
    },
    "network": {
      "bytes_sent": 7340032000,
      "packets_sent": 3600000,
      "network_latency": 50,
      "connection_status": "connected"
    }
  }
}
```

### 获取流日志

获取指定流的运行日志。

**端点**: `GET /streams/{id}/logs`

**路径参数**:
- `id`: 流 ID

**查询参数**:
- `lines` (可选): 返回日志行数，默认 100
- `level` (可选): 日志级别 (`debug`, `info`, `warn`, `error`)
- `since` (可选): 开始时间 (ISO 8601 格式)
- `until` (可选): 结束时间 (ISO 8601 格式)

**响应**:
```json
{
  "success": true,
  "data": {
    "stream_id": "stream1",
    "logs": [
      {
        "timestamp": "2024-01-01T12:00:00Z",
        "level": "info",
        "message": "Starting stream"
      },
      {
        "timestamp": "2024-01-01T12:00:01Z",
        "level": "info",
        "message": "FFmpeg process started with PID 12345"
      },
      {
        "timestamp": "2024-01-01T12:00:02Z",
        "level": "debug",
        "message": "Frame 1 encoded"
      }
    ],
    "total_lines": 100,
    "filtered_lines": 50
  }
}
```

## 文件管理 API

### 获取文件列表

获取指定目录下的视频文件列表。

**端点**: `GET /files`

**查询参数**:
- `path` (可选): 目录路径，默认为当前目录
- `recursive` (可选): 是否递归搜索，默认 `false`
- `extensions` (可选): 文件扩展名过滤，逗号分隔
- `limit` (可选): 限制返回数量
- `offset` (可选): 偏移量

**响应**:
```json
{
  "success": true,
  "data": {
    "files": [
      {
        "name": "video1.mp4",
        "path": "/path/to/video1.mp4",
        "size": 1073741824,
        "modified_at": "2024-01-01T10:00:00Z",
        "duration": 3600.5,
        "video_info": {
          "codec": "h264",
          "resolution": "1920x1080",
          "framerate": 30.0,
          "bitrate": 2048000,
          "audio_codec": "aac",
          "audio_sample_rate": 44100
        }
      }
    ],
    "total": 1,
    "directory": "/path/to",
    "path_exists": true
  }
}
```

### 获取文件信息

获取指定文件的详细信息。

**端点**: `GET /files/info`

**查询参数**:
- `path` (必需): 文件路径

**响应**:
```json
{
  "success": true,
  "data": {
    "name": "video1.mp4",
    "path": "/path/to/video1.mp4",
    "size": 1073741824,
    "modified_at": "2024-01-01T10:00:00Z",
    "duration": 3600.5,
    "video_info": {
      "codec": "h264",
      "resolution": "1920x1080",
      "framerate": 30.0,
      "bitrate": 2048000,
      "audio_codec": "aac",
      "audio_sample_rate": 44100,
      "audio_channels": 2,
      "audio_bitrate": 128000
    },
    "metadata": {
      "title": "Test Video",
      "author": "Test Author",
      "created_at": "2024-01-01T09:00:00Z"
    }
  }
}
```

### 验证文件

验证视频文件是否可以用于推流。

**端点**: `POST /files/validate`

**请求体**:
```json
{
  "path": "/path/to/video1.mp4"
}
```

**响应**:
```json
{
  "success": true,
  "data": {
    "path": "/path/to/video1.mp4",
    "valid": true,
    "issues": [],
    "warnings": [
      "Video bitrate is high, may cause performance issues"
    ],
    "recommendations": [
      "Consider reducing bitrate to 2000k for better performance"
    ]
  }
}
```

## MediaKit 管理 API

### 获取 MediaKit 状态

获取 MediaKit 服务器状态。

**端点**: `GET /mediakit/status`

**响应**:
```json
{
  "success": true,
  "data": {
    "enabled": true,
    "running": true,
    "version": "1.0.0",
    "uptime": 86400,
    "connections": 3,
    "paths": {
      "total": 5,
      "active": 3
    },
    "endpoints": {
      "rtsp": "rtsp://localhost:554",
      "http": "http://localhost:8889",
      "hls": "http://localhost:8889/stream1/playlist.m3u8"
    }
  }
}
```

### 启动 MediaKit

启动 MediaKit 服务器。

**端点**: `POST /mediakit/start`

**查询参数**:
- `force` (可选): 是否强制重启，默认 `false`

**响应**:
```json
{
  "success": true,
  "data": {
    "started_at": "2024-01-01T12:00:00Z",
    "process_id": 54321
  },
  "message": "MediaKit 启动成功"
}
```

### 停止 MediaKit

停止 MediaKit 服务器。

**端点**: `POST /mediakit/stop`

**查询参数**:
- `force` (可选): 是否强制停止，默认 `false`

**响应**:
```json
{
  "success": true,
  "data": {
    "stopped_at": "2024-01-01T13:00:00Z",
    "duration": 3600
  },
  "message": "MediaKit 停止成功"
}
```

### 重启 MediaKit

重启 MediaKit 服务器。

**端点**: `POST /mediakit/restart`

**查询参数**:
- `force` (可选): 是否强制重启，默认 `false`

**响应**:
```json
{
  "success": true,
  "data": {
    "restarted_at": "2024-01-01T13:00:00Z",
    "process_id": 54322
  },
  "message": "MediaKit 重启成功"
}
```

### 获取 MediaKit 配置

获取 MediaKit 服务器配置。

**端点**: `GET /mediakit/config`

**响应**:
```json
{
  "success": true,
  "data": {
    "rtsp": {
      "enabled": true,
      "port": 554,
      "auth": false
    },
    "http": {
      "enabled": true,
      "port": 8889,
      "auth": false
    },
    "hls": {
      "enabled": true,
      "time_scale": 90000,
      "segment_duration": 10000000
    },
    "webrtc": {
      "enabled": false
    }
  }
}
```

### 更新 MediaKit 配置

更新 MediaKit 服务器配置。

**端点**: `PUT /mediakit/config`

**请求体**:
```json
{
  "rtsp": {
    "enabled": true,
    "port": 554,
    "auth": false
  },
  "http": {
    "enabled": true,
    "port": 8889,
    "auth": false
  }
}
```

**响应**:
```json
{
  "success": true,
  "data": {
    "updated_at": "2024-01-01T13:00:00Z"
  },
  "message": "MediaKit 配置更新成功"
}
```

## 性能监控 API

### 获取系统指标

获取系统性能指标。

**端点**: `GET /performance/metrics`

**查询参数**:
- `duration` (可选): 时间范围 (`1m`, `5m`, `15m`, `1h`, `1d`)
- `interval` (可选): 采样间隔 (`1s`, `5s`, `1m`, `5m`)

**响应**:
```json
{
  "success": true,
  "data": {
    "metrics": [
      {
        "timestamp": "2024-01-01T12:00:00Z",
        "cpu_usage": 45.2,
        "memory_usage": 2147483648,
        "disk_usage": 1073741824,
        "network_in": 1048576,
        "network_out": 2097152
      }
    ],
    "duration": "5m",
    "interval": "5s"
  }
}
```

### 获取性能报告

获取详细的性能分析报告。

**端点**: `GET /performance/report`

**查询参数**:
- `period` (可选): 报告周期 (`hour`, `day`, `week`, `month`)

**响应**:
```json
{
  "success": true,
  "data": {
    "period": "day",
    "summary": {
      "avg_cpu_usage": 42.5,
      "max_cpu_usage": 78.3,
      "avg_memory_usage": 2147483648,
      "max_memory_usage": 4294967296,
      "total_streams_processed": 150,
      "avg_stream_duration": 3600,
      "error_rate": 0.02
    },
    "recommendations": [
      "Consider increasing memory allocation for better performance",
      "Network bandwidth usage is optimal"
    ],
    "alerts": [
      {
        "type": "warning",
        "message": "High CPU usage detected at 14:30",
        "timestamp": "2024-01-01T14:30:00Z"
      }
    ]
  }
}
```

### 获取资源限制

获取当前资源限制配置。

**端点**: `GET /performance/limits`

**响应**:
```json
{
  "success": true,
  "data": {
    "max_concurrent_streams": 10,
    "max_total_bitrate": 104857600,
    "max_cpu_usage": 80.0,
    "max_memory_usage": 8589934592,
    "max_disk_usage": 107374182400
  }
}
```

### 更新资源限制

更新资源限制配置。

**端点**: `PUT /performance/limits`

**请求体**:
```json
{
  "max_concurrent_streams": 15,
  "max_total_bitrate": 157286400,
  "max_cpu_usage": 85.0,
  "max_memory_usage": 10737418240
}
```

**响应**:
```json
{
  "success": true,
  "data": {
    "updated_at": "2024-01-01T13:00:00Z"
  },
  "message": "资源限制更新成功"
}
```

## WebSocket API

### 连接

建立 WebSocket 连接以接收实时更新。

**连接地址**: `ws://localhost:8080/ws`

### 消息格式

#### 客户端订阅

客户端可以订阅特定类型的事件：

```json
{
  "type": "subscribe",
  "channels": [
    "stream_status",
    "system_stats",
    "alerts"
  ],
  "filters": {
    "stream_ids": ["stream1", "stream2"]
  }
}
```

#### 服务器推送

服务器会推送以下类型的消息：

##### 流状态更新
```json
{
  "type": "stream_status_update",
  "data": {
    "stream_id": "stream1",
    "status": "running",
    "fps": 29.8,
    "bitrate": 2048000,
    "timestamp": "2024-01-01T12:00:00Z"
  }
}
```

##### 系统统计更新
```json
{
  "type": "system_stats_update",
  "data": {
    "cpu_usage": 45.2,
    "memory_usage": 2147483648,
    "active_streams": 3,
    "timestamp": "2024-01-01T12:00:00Z"
  }
}
```

##### 错误通知
```json
{
  "type": "error_notification",
  "data": {
    "stream_id": "stream1",
    "error": "FFmpeg process crashed",
    "timestamp": "2024-01-01T12:00:00Z"
  }
}
```

##### 性能警告
```json
{
  "type": "performance_alert",
  "data": {
    "alert_type": "cpu_high",
    "current_value": 85.5,
    "threshold": 80.0,
    "timestamp": "2024-01-01T12:00:00Z"
  }
}
```

## 错误代码

| 错误代码 | HTTP状态码 | 说明 |
|----------|------------|------|
| `STREAM_NOT_FOUND` | 404 | 流不存在 |
| `STREAM_ALREADY_EXISTS` | 409 | 流已存在 |
| `STREAM_ALREADY_RUNNING` | 409 | 流已在运行 |
| `STREAM_NOT_RUNNING` | 409 | 流未运行 |
| `INVALID_STREAM_CONFIG` | 400 | 流配置无效 |
| `FILE_NOT_FOUND` | 404 | 文件不存在 |
| `INVALID_FILE_FORMAT` | 400 | 文件格式无效 |
| `FFMPEG_ERROR` | 500 | FFmpeg 错误 |
| `MEDIAMTX_ERROR` | 500 | MediaKit 错误 |
| `RESOURCE_LIMIT_EXCEEDED` | 429 | 资源限制超出 |
| `PERMISSION_DENIED` | 403 | 权限不足 |
| `INTERNAL_ERROR` | 500 | 内部错误 |

## 使用示例

### cURL 示例

#### 创建并启动流
```bash
# 创建流
curl -X POST http://localhost:8080/api/streams \
  -H "Content-Type: application/json" \
  -d '{
    "video_path": "/path/to/video.mp4",
    "rtsp_url": "rtsp://localhost:554/live/test",
    "loop": true,
    "bitrate": "2000k"
  }'

# 启动流
curl -X POST http://localhost:8080/api/streams/test/start

# 获取状态
curl http://localhost:8080/api/streams/test/status
```

#### 批量操作
```bash
# 获取所有流
curl http://localhost:8080/api/streams

# 停止所有运行中的流
curl -X POST http://localhost:8080/api/streams/batch/stop \
  -H "Content-Type: application/json" \
  -d '{
    "stream_ids": ["stream1", "stream2", "stream3"]
  }'
```

### JavaScript 示例

```javascript
// 创建流管理类
class StreamManager {
  constructor(baseUrl = 'http://localhost:8080/api') {
    this.baseUrl = baseUrl;
  }

  async createStream(config) {
    const response = await fetch(`${this.baseUrl}/streams`, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
      },
      body: JSON.stringify(config),
    });
    return response.json();
  }

  async startStream(streamId) {
    const response = await fetch(`${this.baseUrl}/streams/${streamId}/start`, {
      method: 'POST',
    });
    return response.json();
  }

  async getStreamStatus(streamId) {
    const response = await fetch(`${this.baseUrl}/streams/${streamId}/status`);
    return response.json();
  }

  // WebSocket 连接
  connectWebSocket() {
    const ws = new WebSocket('ws://localhost:8080/ws');
    
    ws.onmessage = (event) => {
      const message = JSON.parse(event.data);
      console.log('Received:', message);
    };
    
    // 订阅事件
    ws.onopen = () => {
      ws.send(JSON.stringify({
        type: 'subscribe',
        channels: ['stream_status', 'system_stats']
      }));
    };
    
    return ws;
  }
}

// 使用示例
const manager = new StreamManager();

// 创建并启动流
manager.createStream({
  video_path: '/path/to/video.mp4',
  rtsp_url: 'rtsp://localhost:554/live/test',
  loop: true
}).then(result => {
  if (result.success) {
    return manager.startStream('test');
  }
}).then(result => {
  console.log('Stream started:', result);
});

// 连接 WebSocket
const ws = manager.connectWebSocket();
```

### Python 示例

```python
import requests
import websocket
import json

class StreamManager:
    def __init__(self, base_url='http://localhost:8080/api'):
        self.base_url = base_url
    
    def create_stream(self, config):
        response = requests.post(
            f'{self.base_url}/streams',
            json=config
        )
        return response.json()
    
    def start_stream(self, stream_id):
        response = requests.post(
            f'{self.base_url}/streams/{stream_id}/start'
        )
        return response.json()
    
    def get_stream_status(self, stream_id):
        response = requests.get(
            f'{self.base_url}/streams/{stream_id}/status'
        )
        return response.json()
    
    def connect_websocket(self):
        def on_message(ws, message):
            data = json.loads(message)
            print(f"Received: {data}")
        
        def on_open(ws):
            subscribe_msg = {
                'type': 'subscribe',
                'channels': ['stream_status', 'system_stats']
            }
            ws.send(json.dumps(subscribe_msg))
        
        ws = websocket.WebSocketApp(
            'ws://localhost:8080/ws',
            on_message=on_message,
            on_open=on_open
        )
        return ws

# 使用示例
manager = StreamManager()

# 创建并启动流
result = manager.create_stream({
    'video_path': '/path/to/video.mp4',
    'rtsp_url': 'rtsp://localhost:554/live/test',
    'loop': True
})

if result['success']:
    start_result = manager.start_stream('test')
    print(f"Stream started: {start_result}")

# 连接 WebSocket
ws = manager.connect_websocket()
ws.run_forever()
```