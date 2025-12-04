use std::time::Duration;
use serde::{Deserialize, Serialize};
use log::{debug, info, warn, error};
use reqwest;
use tokio::time::sleep;
use crate::error::{AppError, Result};

pub mod client;
pub mod config;

pub use client::MediaKitClient;
pub use config::MediaKitConfig;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaKitStatus {
    pub is_running: bool,
    pub version: String,
    pub uptime: u64,
    pub cpu_usage: f64,
    pub memory_usage: u64,
    pub active_connections: u32,
    pub total_connections: u32,
    pub rtsp_port: u16,
    pub http_port: u16,
    pub https_port: u16,
}

impl Default for MediaKitStatus {
    fn default() -> Self {
        Self {
            is_running: false,
            version: "Unknown".to_string(),
            uptime: 0,
            cpu_usage: 0.0,
            memory_usage: 0,
            active_connections: 0,
            total_connections: 0,
            rtsp_port: 554,
            http_port: 8889,
            https_port: 8888,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamInfo {
    pub name: String,
    pub path: String,
    pub type_: String,
    pub state: String,
    pub ready: bool,
    pub readers: u32,
    pub bytes_sent: u64,
    pub last_frame_time: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathConfig {
    pub name: String,
    pub source: String,
    pub source_on_demand: bool,
    pub source_fallback: Option<String>,
    pub record: Option<bool>,
    pub record_path: Option<String>,
    pub publish: Option<bool>,
    pub publish_user: Option<String>,
    publish_pass: Option<String>,
    pub read_user: Option<String>,
    pub read_pass: Option<String>,
}

pub struct MediaKitManager {
    config: MediaKitConfig,
    client: MediaKitClient,
}

impl MediaKitManager {
    pub fn new(config: MediaKitConfig) -> Self {
        let client = MediaKitClient::new(&config.http_url());
        Self {
            config,
            client,
        }
    }

    pub async fn check_status(&self) -> Result<MediaKitStatus> {
        debug!("Checking MediaKit status at {}", self.config.http_url());

        // First check if the service is accessible
        match self.client.get_global_config().await {
            Ok(global_config) => {
                debug!("MediaKit is accessible, getting detailed status");
                
                // Get version info
                let version = global_config.get("version")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Unknown")
                    .to_string();

                // Get process info if available
                let process_info = self.client.get_process_info().await.unwrap_or_default();

                // Get paths info
                let paths_info = self.client.get_paths_config().await.unwrap_or_default();
                let active_connections = paths_info.len() as u32;

                Ok(MediaKitStatus {
                    is_running: true,
                    version,
                    uptime: process_info.uptime,
                    cpu_usage: process_info.cpu_usage,
                    memory_usage: process_info.memory_usage,
                    active_connections,
                    total_connections: active_connections, // This is a simplification
                    rtsp_port: self.config.rtsp_port,
                    http_port: self.config.http_port,
                    https_port: self.config.https_port,
                })
            }
            Err(e) => {
                warn!("MediaKit is not accessible: {}", e);
                Ok(MediaKitStatus::default())
            }
        }
    }

    pub async fn start(&self) -> Result<()> {
        info!("Starting MediaKit server...");

        if self.is_running().await? {
            info!("MediaKit is already running");
            return Ok(());
        }

        // Start using Docker if configured
        if self.config.use_docker {
            self.start_docker().await?;
        } else {
            return Err(AppError::ConfigError("MediaKit auto-start is only supported with Docker".to_string()));
        }

        // Wait for startup
        self.wait_for_ready().await?;

        info!("MediaKit server started successfully");
        Ok(())
    }

    pub async fn stop(&self) -> Result<()> {
        info!("Stopping MediaKit server...");

        if !self.is_running().await? {
            info!("MediaKit is not running");
            return Ok(());
        }

        if self.config.use_docker {
            self.stop_docker().await?;
        } else {
            return Err(AppError::ConfigError("MediaKit auto-stop is only supported with Docker".to_string()));
        }

        info!("MediaKit server stopped successfully");
        Ok(())
    }

    pub async fn restart(&self) -> Result<()> {
        info!("Restarting MediaKit server...");
        self.stop().await?;
        self.start().await?;
        info!("MediaKit server restarted successfully");
        Ok(())
    }

    pub async fn is_running(&self) -> Result<bool> {
        let status = self.check_status().await?;
        Ok(status.is_running)
    }

    pub async fn wait_for_ready(&self) -> Result<()> {
        info!("Waiting for MediaKit to be ready...");
        
        let mut attempts = 0;
        let max_attempts = 30; // Wait up to 30 seconds
        
        while attempts < max_attempts {
            if self.is_running().await? {
                info!("MediaKit is ready");
                return Ok(());
            }
            
            sleep(Duration::from_secs(1)).await;
            attempts += 1;
        }

        Err(AppError::ProcessError("MediaKit failed to start within timeout".to_string()))
    }

    pub async fn create_path(&self, path_config: &PathConfig) -> Result<()> {
        debug!("Creating MediaKit path: {}", path_config.name);
        
        let mut paths_config = self.client.get_paths_config().await?;
        paths_config.insert(path_config.name.clone(), serde_json::to_value(path_config)?);
        
        self.client.set_paths_config(&paths_config).await?;
        info!("Created MediaKit path: {}", path_config.name);
        Ok(())
    }

    pub async fn delete_path(&self, path_name: &str) -> Result<()> {
        debug!("Deleting MediaKit path: {}", path_name);
        
        let mut paths_config = self.client.get_paths_config().await?;
        paths_config.remove(path_name);
        
        self.client.set_paths_config(&paths_config).await?;
        info!("Deleted MediaKit path: {}", path_name);
        Ok(())
    }

    pub async fn get_stream_info(&self, path_name: &str) -> Result<Option<StreamInfo>> {
        debug!("Getting stream info for path: {}", path_name);
        
        let paths_info = self.client.get_paths_info().await?;
        
        if let Some(path_info) = paths_info.get(path_name) {
            let stream_info = StreamInfo {
                name: path_name.to_string(),
                path: path_name.to_string(),
                type_: path_info.get("type")
                    .and_then(|t| t.as_str())
                    .unwrap_or("unknown")
                    .to_string(),
                state: path_info.get("state")
                    .and_then(|s| s.as_str())
                    .unwrap_or("unknown")
                    .to_string(),
                ready: path_info.get("ready")
                    .and_then(|r| r.as_bool())
                    .unwrap_or(false),
                readers: path_info.get("readerCount")
                    .and_then(|r| r.as_u64())
                    .unwrap_or(0) as u32,
                bytes_sent: path_info.get("bytesSent")
                    .and_then(|b| b.as_u64())
                    .unwrap_or(0),
                last_frame_time: path_info.get("lastFrameTime")
                    .and_then(|t| t.as_u64()),
            };
            
            Ok(Some(stream_info))
        } else {
            Ok(None)
        }
    }

    pub async fn list_streams(&self) -> Result<Vec<StreamInfo>> {
        debug!("Listing all MediaKit streams");
        
        let paths_info = self.client.get_paths_info().await?;
        let mut streams = Vec::new();
        
        for (path_name, path_info) in paths_info {
            let stream_info = StreamInfo {
                name: path_name.clone(),
                path: path_name,
                type_: path_info.get("type")
                    .and_then(|t| t.as_str())
                    .unwrap_or("unknown")
                    .to_string(),
                state: path_info.get("state")
                    .and_then(|s| s.as_str())
                    .unwrap_or("unknown")
                    .to_string(),
                ready: path_info.get("ready")
                    .and_then(|r| r.as_bool())
                    .unwrap_or(false),
                readers: path_info.get("readerCount")
                    .and_then(|r| r.as_u64())
                    .unwrap_or(0) as u32,
                bytes_sent: path_info.get("bytesSent")
                    .and_then(|b| b.as_u64())
                    .unwrap_or(0),
                last_frame_time: path_info.get("lastFrameTime")
                    .and_then(|t| t.as_u64()),
            };
            
            streams.push(stream_info);
        }
        
        Ok(streams)
    }

    async fn start_docker(&self) -> Result<()> {
        info!("Starting MediaKit using Docker...");
        
        let output = tokio::process::Command::new("docker")
            .args(&[
                "run", "-d",
                "--name", "rtsp-mediakit",
                "--restart", "unless-stopped",
                "-p", &format!("{}:554", self.config.rtsp_port),
                "-p", &format!("{}:8889", self.config.http_port),
                "-p", &format!("{}:8888", self.config.https_port),
                "-p", "1935:1935",
                "-p", "8888:8888",
                "-p", "8443:8443",
                "-p", "8890:8890/udp",
                "-p", "8189:8189/udp",
                "-p", "8000:8000/udp",
                "-p", "9000:9000/udp",
                &self.config.docker_image
            ])
            .output()
            .await
            .map_err(|e| AppError::ProcessError(format!("Failed to start MediaKit Docker container: {}", e)))?;

        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            return Err(AppError::ProcessError(format!("MediaKit Docker container failed to start: {}", error)));
        }

        let container_id = String::from_utf8_lossy(&output.stdout).trim().to_string();
        info!("MediaKit Docker container started with ID: {}", container_id);
        Ok(())
    }

    async fn stop_docker(&self) -> Result<()> {
        info!("Stopping MediaKit Docker container...");
        
        let output = tokio::process::Command::new("docker")
            .args(&["stop", "rtsp-mediakit"])
            .output()
            .await
            .map_err(|e| AppError::ProcessError(format!("Failed to stop MediaKit Docker container: {}", e)))?;

        if !output.status.success() {
            warn!("Failed to stop MediaKit Docker container: {}", String::from_utf8_lossy(&output.stderr));
        }

        // Remove the container
        let output = tokio::process::Command::new("docker")
            .args(&["rm", "rtsp-mediakit"])
            .output()
            .await
            .map_err(|e| AppError::ProcessError(format!("Failed to remove MediaKit Docker container: {}", e)))?;

        if !output.status.success() {
            warn!("Failed to remove MediaKit Docker container: {}", String::from_utf8_lossy(&output.stderr));
        }

        info!("MediaKit Docker container stopped");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mediakit::config::MediaKitConfig;

    #[tokio::test]
    async fn test_mediakit_manager_creation() {
        let config = MediaKitConfig::default();
        let manager = MediaKitManager::new(config);
        
        // Test that manager is created successfully
        assert_eq!(manager.config.rtsp_port, 554);
        assert_eq!(manager.config.http_port, 8889);
    }

    #[tokio::test]
    async fn test_status_check() {
        let config = MediaKitConfig::default();
        let manager = MediaKitManager::new(config);
        
        // This will likely fail unless MediaKit is actually running
        let status = manager.check_status().await;
        // We don't assert here since it depends on the environment
    }
}
