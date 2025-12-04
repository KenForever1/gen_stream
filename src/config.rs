use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use crate::error::{AppError, Result};
use crate::models::StreamConfig;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub server: ServerConfig,
    pub mediakit: MediaKitConfig,
    pub ffmpeg: FFmpegConfig,
    #[serde(default)]
    pub streams: Vec<StreamConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub static_dir: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaKitConfig {
    pub enabled: bool,
    pub docker_image: String,
    pub rtsp_port: u16,
    pub http_port: u16,
    pub auto_start: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FFmpegConfig {
    pub binary_path: PathBuf,
    pub default_codec: String,
    pub default_bitrate: u32,
    pub default_resolution: String,
    pub log_level: String,
}

// #[derive(Debug, Clone, Serialize, Deserialize)]
// pub struct StreamConfig {
//     pub id: String,
//     pub name: String,
//     pub video_path: PathBuf,
//     pub rtsp_url: String,
//     pub codec: Option<String>,
//     pub bitrate: Option<u32>,
//     pub resolution: Option<String>,
//     pub loop_count: Option<i32>,
//     pub enabled: bool,
// }

impl Default for Config {
    fn default() -> Self {
        Self {
            server: ServerConfig {
                host: "127.0.0.1".to_string(),
                port: 8080,
                static_dir: PathBuf::from("web"),
            },
            mediakit: MediaKitConfig {
                enabled: true,
                docker_image: "zlmediakit/zlmediakit:master".to_string(),
                rtsp_port: 554,
                http_port: 8080,
                auto_start: true,
            },
            ffmpeg: FFmpegConfig {
                binary_path: PathBuf::from("ffmpeg"),
                default_codec: "copy".to_string(),
                default_bitrate: 2000000,
                default_resolution: "1920x1080".to_string(),
                log_level: "info".to_string(),
            },
            streams: Vec::new(),
        }
    }
}

impl Config {
    pub async fn load<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path = path.as_ref();
        
        if !path.exists() {
            log::warn!("Configuration file not found: {}, creating default config", path.display());
            let default_config = Config::default();
            default_config.save(path).await?;
            return Ok(default_config);
        }

        let content = tokio::fs::read_to_string(path).await?;
        
        // Parse as a generic TOML value first to handle missing fields gracefully
        let value: toml::Value = toml::from_str(&content)
            .map_err(|e| AppError::ConfigError(format!("Failed to parse TOML: {}", e)))?;
        
        // Check if streams field exists before converting
        // let has_streams = value.get("streams").is_some();
        
        // Convert to Config, handling missing streams field
        let config: Config = value.try_into()
            .map_err(|e| AppError::ConfigError(format!("Failed to convert TOML to config: {}", e)))?;

        // Ensure streams field exists and is properly initialized
        // if has_streams {
            // config.streams = Vec::new();
        // }

        // Validate configuration
        config.validate()?;

        Ok(config)
    }

    pub async fn save<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let content = toml::to_string_pretty(self)
            .map_err(|e| AppError::ConfigError(format!("Failed to serialize config: {}", e)))?;
        
        // Create parent directory if it doesn't exist
        if let Some(parent) = path.as_ref().parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        tokio::fs::write(path, content).await?;
        Ok(())
    }

    /// 保存流配置到指定的配置文件
    pub async fn save_streams<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let config_with_streams = Config {
            streams: self.streams.clone(),
            ..Config::default()
        };
        
        let content = toml::to_string_pretty(&config_with_streams)
            .map_err(|e| AppError::ConfigError(format!("Failed to serialize streams config: {}", e)))?;
        
        if let Some(parent) = path.as_ref().parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        tokio::fs::write(path, content).await?;
        Ok(())
    }

    /// 从指定配置文件加载流配置
    pub async fn load_streams<P: AsRef<Path>>(&mut self, path: P) -> Result<()> {
        let path = path.as_ref();
        
        if !path.exists() {
            log::warn!("Streams configuration file not found: {}, using default streams", path.display());
            return Ok(());
        }

        let content = tokio::fs::read_to_string(path).await?;
        let streams_config: Config = toml::from_str(&content)
            .map_err(|e| AppError::ConfigError(format!("Failed to parse streams config: {}", e)))?;
        
        self.streams = streams_config.streams;
        
        // 验证加载的流配置
        for stream in &self.streams {
            self.validate_stream(stream)?;
        }

        log::info!("Loaded {} streams from configuration", self.streams.len());
        Ok(())
    }

    /// 从当前配置创建仅包含流配置的副本
    pub fn streams_only(&self) -> Self {
        Config {
            streams: self.streams.clone(),
            ..Config::default()
        }
    }

    pub fn validate(&self) -> Result<()> {
        // Validate server configuration
        if self.server.port == 0 {
            return Err(AppError::ConfigError("Server port cannot be 0".to_string()));
        }

        // Validate MediaKit configuration
        if self.mediakit.enabled {
            if self.mediakit.rtsp_port == 0 {
                return Err(AppError::ConfigError("MediaKit RTSP port cannot be 0".to_string()));
            }
            if self.mediakit.http_port == 0 {
                return Err(AppError::ConfigError("MediaKit HTTP port cannot be 0".to_string()));
            }
        }

        // Validate FFmpeg configuration
        if self.ffmpeg.binary_path.as_os_str().is_empty() {
            return Err(AppError::ConfigError("FFmpeg binary path cannot be empty".to_string()));
        }

        // Validate stream configurations
        for stream in &self.streams {
            if stream.id.is_empty() {
                return Err(AppError::ConfigError("Stream ID cannot be empty".to_string()));
            }
            if stream.video_path.as_str().is_empty() {
                return Err(AppError::ConfigError("Stream video path cannot be empty".to_string()));
            }
            if stream.rtsp_url.is_empty() {
                return Err(AppError::ConfigError("Stream RTSP URL cannot be empty".to_string()));
            }
        }

        Ok(())
    }

    pub fn add_stream(&mut self, stream: StreamConfig) -> Result<()> {
        // Check if stream ID already exists
        if self.streams.iter().any(|s| s.id == stream.id) {
            return Err(AppError::ConfigError(format!("Stream with ID '{}' already exists", stream.id)));
        }

        // Validate the stream
        self.validate_stream(&stream)?;
        self.streams.push(stream);
        Ok(())
    }

    pub fn remove_stream(&mut self, id: &str) -> Result<()> {
        let index = self.streams.iter()
            .position(|s| s.id == id)
            .ok_or_else(|| AppError::NotFound(format!("Stream with ID '{}' not found", id)))?;
        
        self.streams.remove(index);
        Ok(())
    }

    pub fn update_stream(&mut self, stream: StreamConfig) -> Result<()> {
        // Validate the stream
        self.validate_stream(&stream)?;

        let index = self.streams.iter()
            .position(|s| s.id == stream.id)
            .ok_or_else(|| AppError::NotFound(format!("Stream with ID '{}' not found", stream.id)))?;
        
        self.streams[index] = stream;
        Ok(())
    }

    fn validate_stream(&self, stream: &StreamConfig) -> Result<()> {
        if stream.id.is_empty() {
            return Err(AppError::ConfigError("Stream ID cannot be empty".to_string()));
        }
        if stream.video_path.as_str().is_empty() {
            return Err(AppError::ConfigError("Stream video path cannot be empty".to_string()));
        }
        if stream.rtsp_url.is_empty() {
            return Err(AppError::ConfigError("Stream RTSP URL cannot be empty".to_string()));
        }
        Ok(())
    }
}
