MediaServer使用(ZLMediaKit/ZLMediaKit)[https://github.com/ZLMediaKit/ZLMediaKit]中的流服务器。
采用ffmpeg进行推流，暴露rtsp流地址。
使用方法：
```bash
#此镜像为github action 持续集成自动编译推送，跟代码(master分支)保持最新状态
docker run -id -p 1935:1935 -p 8080:80 -p 8443:443 -p 8554:554 -p 10000:10000 -p 10000:10000/udp -p 8000:8000/udp -p 9000:9000/udp zlmediakit/zlmediakit:master
```

```bash
#!/bin/bash
j=$1
for ((i=0; i<j; i++))
do
ffmpeg -re -stream_loop -1 -i /Users/xxx/Downloads/1.mp4 -c copy -f rtsp rtsp://127.0.0.1:554/live/stream12 &
sleep 1
done
```