use std::collections::HashMap;
use serde_json::Value;
use log::{debug, warn};
use reqwest;
use crate::error::{AppError, Result};

#[derive(Debug, Clone)]
pub struct MediaKitClient {
    client: reqwest::Client,
    base_url: String,
}

#[derive(Debug, Clone, Default)]
pub struct ProcessInfo {
    pub uptime: u64,
    pub cpu_usage: f64,
    pub memory_usage: u64,
}

impl MediaKitClient {
    pub fn new(base_url: &str) -> Self {
        Self {
            client: reqwest::Client::new(),
            base_url: base_url.trim_end_matches('/').to_string(),
        }
    }

    async fn make_request(&self, endpoint: &str) -> Result<Value> {
        let url = format!("{}/v2{}", self.base_url, endpoint);
        debug!("Making MediaKit API request: {}", url);

        let response = self.client
            .get(&url)
            .send()
            .await
            .map_err(|e| AppError::NetworkError(format!("Failed to connect to MediaKit: {}", e)))?;

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response.text().await.unwrap_or_default();
            return Err(AppError::ApiError(format!(
                "MediaKit API error: {} - {}", 
                status, 
                error_text
            )));
        }

        let json: Value = response.json().await
            .map_err(|e| AppError::JsonError(e))?;

        debug!("MediaKit API response: {}", json);
        Ok(json)
    }

    async fn make_post_request(&self, endpoint: &str, data: &Value) -> Result<Value> {
        let url = format!("{}/v2{}", self.base_url, endpoint);
        debug!("Making MediaKit API POST request: {}", url);

        let response = self.client
            .post(&url)
            .header("Content-Type", "application/json")
            .json(data)
            .send()
            .await
            .map_err(|e| AppError::NetworkError(format!("Failed to connect to MediaKit: {}", e)))?;

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response.text().await.unwrap_or_default();
            return Err(AppError::ApiError(format!(
                "MediaKit API error: {} - {}", 
                status, 
                error_text
            )));
        }

        let json: Value = response.json().await
            .map_err(|e| AppError::JsonError(e))?;

        debug!("MediaKit API response: {}", json);
        Ok(json)
    }

    // Global configuration
    pub async fn get_global_config(&self) -> Result<HashMap<String, Value>> {
        let response = self.make_request("/config/global/get").await?;
        
        if let Some(config) = response.as_object() {
            Ok(config.clone())
        } else {
            Err(AppError::ApiError("Invalid response format".to_string()))
        }
    }

    pub async fn set_global_config(&self, config: &HashMap<String, Value>) -> Result<()> {
        self.make_post_request("/config/global/set", &Value::Object(config.clone())).await?;
        Ok(())
    }

    // Path configuration
    pub async fn get_paths_config(&self) -> Result<HashMap<String, Value>> {
        let response = self.make_request("/config/paths/get").await?;
        
        if let Some(paths) = response.as_object() {
            Ok(paths.clone())
        } else {
            Err(AppError::ApiError("Invalid response format".to_string()))
        }
    }

    pub async fn set_paths_config(&self, paths: &HashMap<String, Value>) -> Result<()> {
        self.make_post_request("/config/paths/set", &Value::Object(paths.clone())).await?;
        Ok(())
    }

    pub async fn add_path(&self, name: &str, config: &Value) -> Result<()> {
        let mut paths = self.get_paths_config().await?;
        paths.insert(name.to_string(), config.clone());
        self.set_paths_config(&paths).await
    }

    pub async fn remove_path(&self, name: &str) -> Result<()> {
        let mut paths = self.get_paths_config().await?;
        paths.remove(name);
        self.set_paths_config(&paths).await
    }

    // Path information
    pub async fn get_paths_info(&self) -> Result<HashMap<String, Value>> {
        let response = self.make_request("/v3/paths/get").await?;
        
        if let Some(paths) = response.as_object() {
            Ok(paths.clone())
        } else {
            Err(AppError::ApiError("Invalid response format".to_string()))
        }
    }

    pub async fn get_path_info(&self, name: &str) -> Result<Option<Value>> {
        let paths = self.get_paths_info().await?;
        Ok(paths.get(name).cloned())
    }

    // Process information
    pub async fn get_process_info(&self) -> Result<ProcessInfo> {
        let response = self.make_request("/v3/process/get").await?;
        
        if let Some(process) = response.as_object() {
            let uptime = process.get("uptime")
                .and_then(|u| u.as_u64())
                .unwrap_or(0);
            
            let cpu_usage = process.get("cpuUsage")
                .and_then(|c| c.as_f64())
                .unwrap_or(0.0);
            
            let memory_usage = process.get("memoryUsage")
                .and_then(|m| m.as_u64())
                .unwrap_or(0);

            Ok(ProcessInfo {
                uptime,
                cpu_usage,
                memory_usage,
            })
        } else {
            Ok(ProcessInfo::default())
        }
    }

    // Stream management
    pub async fn start_stream(&self, path_name: &str) -> Result<()> {
        let url = format!("/v3/paths/{}/start", path_name);
        self.make_request(&url).await?;
        Ok(())
    }

    pub async fn stop_stream(&self, path_name: &str) -> Result<()> {
        let url = format!("/v3/paths/{}/stop", path_name);
        self.make_request(&url).await?;
        Ok(())
    }

    // Recording management
    pub async fn start_recording(&self, path_name: &str) -> Result<()> {
        let url = format!("/v3/paths/{}/record/start", path_name);
        self.make_request(&url).await?;
        Ok(())
    }

    pub async fn stop_recording(&self, path_name: &str) -> Result<()> {
        let url = format!("/v3/paths/{}/record/stop", path_name);
        self.make_request(&url).await?;
        Ok(())
    }

    // Authentication
    pub async fn get_auth_config(&self) -> Result<HashMap<String, Value>> {
        let response = self.make_request("/config/auth/get").await?;
        
        if let Some(auth) = response.as_object() {
            Ok(auth.clone())
        } else {
            Err(AppError::ApiError("Invalid response format".to_string()))
        }
    }

    pub async fn set_auth_config(&self, config: &HashMap<String, Value>) -> Result<()> {
        self.make_post_request("/config/auth/set", &Value::Object(config.clone())).await?;
        Ok(())
    }

    // SSL/TLS configuration
    pub async fn get_ssl_config(&self) -> Result<HashMap<String, Value>> {
        let response = self.make_request("/config/sslcert/get").await?;
        
        if let Some(ssl) = response.as_object() {
            Ok(ssl.clone())
        } else {
            Err(AppError::ApiError("Invalid response format".to_string()))
        }
    }

    pub async fn set_ssl_config(&self, config: &HashMap<String, Value>) -> Result<()> {
        self.make_post_request("/config/sslcert/set", &Value::Object(config.clone())).await?;
        Ok(())
    }

    // WebRTC configuration
    pub async fn get_webrtc_config(&self) -> Result<HashMap<String, Value>> {
        let response = self.make_request("/config/webrtc/get").await?;
        
        if let Some(webrtc) = response.as_object() {
            Ok(webrtc.clone())
        } else {
            Err(AppError::ApiError("Invalid response format".to_string()))
        }
    }

    pub async fn set_webrtc_config(&self, config: &HashMap<String, Value>) -> Result<()> {
        self.make_post_request("/config/webrtc/set", &Value::Object(config.clone())).await?;
        Ok(())
    }

    // HLS configuration
    pub async fn get_hls_config(&self) -> Result<HashMap<String, Value>> {
        let response = self.make_request("/config/hls/get").await?;
        
        if let Some(hls) = response.as_object() {
            Ok(hls.clone())
        } else {
            Err(AppError::ApiError("Invalid response format".to_string()))
        }
    }

    pub async fn set_hls_config(&self, config: &HashMap<String, Value>) -> Result<()> {
        self.make_post_request("/config/hls/set", &Value::Object(config.clone())).await?;
        Ok(())
    }

    // RTMP configuration
    pub async fn get_rtmp_config(&self) -> Result<HashMap<String, Value>> {
        let response = self.make_request("/config/rtmp/get").await?;
        
        if let Some(rtmp) = response.as_object() {
            Ok(rtmp.clone())
        } else {
            Err(AppError::ApiError("Invalid response format".to_string()))
        }
    }

    pub async fn set_rtmp_config(&self, config: &HashMap<String, Value>) -> Result<()> {
        self.make_post_request("/config/rtmp/set", &Value::Object(config.clone())).await?;
        Ok(())
    }

    // Health check
    pub async fn health_check(&self) -> Result<bool> {
        match self.make_request("/config/global/get").await {
            Ok(_) => Ok(true),
            Err(_) => Ok(false),
        }
    }

    // Version information
    pub async fn get_version(&self) -> Result<String> {
        let config = self.get_global_config().await?;
        
        if let Some(version) = config.get("version").and_then(|v| v.as_str()) {
            Ok(version.to_string())
        } else {
            Ok("Unknown".to_string())
        }
    }

    // Server restart
    pub async fn restart_server(&self) -> Result<()> {
        self.make_request("/v3/restart").await?;
        Ok(())
    }

    // Server shutdown
    pub async fn shutdown_server(&self) -> Result<()> {
        self.make_request("/v3/shutdown").await?;
        Ok(())
    }

    // Utility methods
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn set_base_url(&mut self, base_url: &str) {
        self.base_url = base_url.trim_end_matches('/').to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mediakit::config::MediaKitConfig;

    #[tokio::test]
    async fn test_client_creation() {
        let client = MediaKitClient::new("http://localhost:8889");
        assert_eq!(client.base_url(), "http://localhost:8889");
    }

    #[tokio::test]
    async fn test_health_check() {
        let client = MediaKitClient::new("http://localhost:8889");
        
        // This will likely fail unless MediaKit is actually running
        let is_healthy = client.health_check().await;
        // We don't assert here since it depends on the environment
    }

    #[tokio::test]
    async fn test_base_url_handling() {
        let mut client = MediaKitClient::new("http://localhost:8889/");
        assert_eq!(client.base_url(), "http://localhost:8889");
        
        client.set_base_url("http://localhost:8889/");
        assert_eq!(client.base_url(), "http://localhost:8889");
    }
}
