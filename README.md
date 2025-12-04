## 简介

RTSP Stream Tool 是一个视频流推流工具，支持将本地视频文件通过 RTSP 协议推流到 MediaKit 服务器。该工具提供了直观的 Web 界面和完整的 REST API，支持多路并发推流、实时监控。

### 主要特性

- 🔄 自动循环推流，支持无限循环
- 🌐 Web 界面和 REST API
- 🐳 Docker 集成，支持 MediaKit 服务器

## 使用

```bash
cargo run --bin rtsp-server -- -c ./config.toml
```

浏览器访问：http://127.0.0.1:8080

[使用手册](./docs/user-guide.md)

## 界面

![主界面](./docs/img/1.jpg)
![设置界面](./docs/img/2.jpg)
