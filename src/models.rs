use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc, Duration};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StreamConfig {
    pub id: String,
    pub name: String,
    pub video_path: String,
    pub rtsp_url: String,
    pub codec: Option<String>,
    pub bitrate: Option<u32>,
    pub resolution: Option<String>,
    pub loop_count: Option<i32>,
    pub enabled: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl StreamConfig {
    pub fn new(name: String, video_path: String, rtsp_url: String) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4().to_string(),
            name,
            video_path,
            rtsp_url,
            codec: None,
            bitrate: None,
            resolution: None,
            loop_count: Some(-1), // Default to infinite loop
            enabled: true,
            created_at: now,
            updated_at: now,
        }
    }

    pub fn with_codec(mut self, codec: impl Into<String>) -> Self {
        self.codec = Some(codec.into());
        self
    }

    pub fn with_bitrate(mut self, bitrate: u32) -> Self {
        self.bitrate = Some(bitrate);
        self
    }

    pub fn with_resolution(mut self, resolution: impl Into<String>) -> Self {
        self.resolution = Some(resolution.into());
        self
    }

    pub fn with_loop_count(mut self, loop_count: i32) -> Self {
        self.loop_count = Some(loop_count);
        self
    }

    pub fn update_timestamp(&mut self) {
        self.updated_at = Utc::now();
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamStatus {
    pub id: String,
    pub is_running: bool,
    pub start_time: Option<DateTime<Utc>>,
    pub duration: Option<Duration>,
    pub fps: f32,
    pub bitrate: u32,
    pub frames_encoded: u64,
    pub current_time: f64,
    pub speed: f32,
    pub error: Option<String>,
    pub last_update: DateTime<Utc>,
}

impl StreamStatus {
    pub fn new(id: String) -> Self {
        Self {
            id,
            is_running: false,
            start_time: None,
            duration: None,
            fps: 0.0,
            bitrate: 0,
            frames_encoded: 0,
            current_time: 0.0,
            speed: 0.0,
            error: None,
            last_update: Utc::now(),
        }
    }

    pub fn start(&mut self) {
        self.is_running = true;
        self.start_time = Some(Utc::now());
        self.error = None;
        self.last_update = Utc::now();
    }

    pub fn stop(&mut self) {
        self.is_running = false;
        self.last_update = Utc::now();
    }

    pub fn update(&mut self, fps: f32, bitrate: u32, frames_encoded: u64, current_time: f64, speed: f32) {
        self.fps = fps;
        self.bitrate = bitrate;
        self.frames_encoded = frames_encoded;
        self.current_time = current_time;
        self.speed = speed;
        self.last_update = Utc::now();

        if let Some(start_time) = self.start_time {
            self.duration = Some(Utc::now() - start_time);
        }
    }

    pub fn set_error(&mut self, error: String) {
        self.error = Some(error);
        self.is_running = false;
        self.last_update = Utc::now();
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemStatus {
    pub cpu_usage: f32,
    pub memory_usage: u64,
    pub total_memory: u64,
    pub disk_usage: u64,
    pub total_disk: u64,
    pub active_streams: usize,
    pub total_streams: usize,
    pub mediakit_status: MediaKitStatus,
    pub last_update: DateTime<Utc>,
}

impl SystemStatus {
    pub fn new() -> Self {
        Self {
            cpu_usage: 0.0,
            memory_usage: 0,
            total_memory: 0,
            disk_usage: 0,
            total_disk: 0,
            active_streams: 0,
            total_streams: 0,
            mediakit_status: MediaKitStatus::Unknown,
            last_update: Utc::now(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MediaKitStatus {
    Running,
    Stopped,
    Error(String),
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateStreamRequest {
    pub name: String,
    pub video_path: String,
    pub rtsp_url: String,
    pub codec: Option<String>,
    pub bitrate: Option<u32>,
    pub resolution: Option<String>,
    pub loop_count: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateStreamRequest {
    pub name: Option<String>,
    pub video_path: Option<String>,
    pub rtsp_url: Option<String>,
    pub codec: Option<String>,
    pub bitrate: Option<u32>,
    pub resolution: Option<String>,
    pub loop_count: Option<i32>,
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamResponse {
    pub config: StreamConfig,
    pub status: StreamStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiResponse<T> {
    pub success: bool,
    pub data: Option<T>,
    pub error: Option<String>,
    pub timestamp: DateTime<Utc>,
}

impl<T> ApiResponse<T> {
    pub fn success(data: T) -> Self {
        Self {
            success: true,
            data: Some(data),
            error: None,
            timestamp: Utc::now(),
        }
    }

    pub fn error(error: String) -> Self {
        Self {
            success: false,
            data: None,
            error: Some(error),
            timestamp: Utc::now(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSocketMessage {
    pub message_type: MessageType,
    pub data: serde_json::Value,
    #[serde(with = "timestamp_serde")]
    pub timestamp: DateTime<Utc>,
}

mod timestamp_serde {
    use chrono::{DateTime, TimeZone, Utc};
    use serde::{self, Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(date: &DateTime<Utc>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&date.to_rfc3339())
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<DateTime<Utc>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = serde_json::Value::deserialize(deserializer)?;
        match value {
            serde_json::Value::Number(num) => {
                if let Some(timestamp) = num.as_i64() {
                    // Handle both seconds and milliseconds timestamp
                    let timestamp_seconds = if timestamp > 1_000_000_000_000 {
                        // Looks like milliseconds (Unix timestamp in milliseconds)
                        timestamp / 1000
                    } else {
                        // Unix timestamp in seconds
                        timestamp
                    };
                    
                    Utc.timestamp_opt(timestamp_seconds, 0)
                        .single()
                        .ok_or_else(|| serde::de::Error::custom("Invalid timestamp"))
                } else {
                    Err(serde::de::Error::custom("Invalid timestamp format"))
                }
            }
            serde_json::Value::String(s) => {
                s.parse().map_err(serde::de::Error::custom)
            }
            _ => Err(serde::de::Error::custom("Invalid timestamp format")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum MessageType {
    StreamStatusUpdate { stream_id: String, status: StreamStatus },
    SystemStatusUpdate { status: SystemStatus },
    StreamCreated { stream: StreamResponse },
    StreamDeleted { stream_id: String },
    StreamStarted { stream_id: String },
    StreamStopped { stream_id: String },
    Error { message: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoMetadata {
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub bitrate: u64,
    pub codec: String,
    pub format: String,
    pub file_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FFmpegProgress {
    pub frame: u64,
    pub fps: f32,
    pub bitrate: u32,
    pub total_size: u64,
    pub out_time: f64,
    pub speed: f32,
    pub progress: f32,
}
