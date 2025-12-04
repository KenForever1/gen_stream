use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaKitConfig {
    pub enabled: bool,
    pub auto_start: bool,
    pub use_docker: bool,
    pub docker_image: String,
    pub rtsp_port: u16,
    pub http_port: u16,
    pub https_port: u16,
    pub webrtc_port: u16,
    pub hls_port: u16,
    pub rtmp_port: u16,
    pub config_dir: Option<PathBuf>,
    pub record_dir: Option<PathBuf>,
    pub ssl_cert_path: Option<PathBuf>,
    pub ssl_key_path: Option<PathBuf>,
    pub auth_enabled: bool,
    pub auth_users: Vec<AuthUser>,
    pub log_level: String,
    pub log_file: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthUser {
    pub username: String,
    pub password: String,
    pub permissions: Vec<String>,
}

impl Default for MediaKitConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            auto_start: true,
            use_docker: true,
            docker_image: "bluenviron/mediamtx:latest".to_string(),
            rtsp_port: 554,
            http_port: 8889,
            https_port: 8888,
            webrtc_port: 8887,
            hls_port: 8889,
            rtmp_port: 1935,
            config_dir: None,
            record_dir: None,
            ssl_cert_path: None,
            ssl_key_path: None,
            auth_enabled: false,
            auth_users: Vec::new(),
            log_level: "info".to_string(),
            log_file: None,
        }
    }
}

impl MediaKitConfig {
    pub fn http_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.http_port)
    }

    pub fn https_url(&self) -> String {
        format!("https://127.0.0.1:{}", self.https_port)
    }

    pub fn rtsp_url(&self, path: &str) -> String {
        format!("rtsp://127.0.0.1:{}/{}", self.rtsp_port, path)
    }

    pub fn webrtc_url(&self) -> String {
        format!("http://127.0.0.1:{}/webrtc", self.webrtc_port)
    }

    pub fn hls_url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}/{}.m3u8", self.hls_port, path)
    }

    pub fn rtmp_url(&self, path: &str) -> String {
        format!("rtmp://127.0.0.1:{}/{}", self.rtmp_port, path)
    }

    pub fn validate(&self) -> Result<(), crate::error::AppError> {
        // Validate ports
        if self.rtsp_port == 0 || self.rtsp_port > 65535 {
            return Err(crate::error::AppError::ConfigError("Invalid RTSP port".to_string()));
        }

        if self.http_port == 0 || self.http_port > 65535 {
            return Err(crate::error::AppError::ConfigError("Invalid HTTP port".to_string()));
        }

        if self.https_port == 0 || self.https_port > 65535 {
            return Err(crate::error::AppError::ConfigError("Invalid HTTPS port".to_string()));
        }

        if self.webrtc_port == 0 || self.webrtc_port > 65535 {
            return Err(crate::error::AppError::ConfigError("Invalid WebRTC port".to_string()));
        }

        if self.hls_port == 0 || self.hls_port > 65535 {
            return Err(crate::error::AppError::ConfigError("Invalid HLS port".to_string()));
        }

        if self.rtmp_port == 0 || self.rtmp_port > 65535 {
            return Err(crate::error::AppError::ConfigError("Invalid RTMP port".to_string()));
        }

        // Check for port conflicts
        let ports = vec![
            self.rtsp_port,
            self.http_port,
            self.https_port,
            self.webrtc_port,
            self.hls_port,
            self.rtmp_port,
        ];

        let mut unique_ports = std::collections::HashSet::new();
        for port in ports {
            if !unique_ports.insert(port) {
                return Err(crate::error::AppError::ConfigError(
                    format!("Port conflict: {} is used by multiple services", port)
                ));
            }
        }

        // Validate SSL configuration
        if self.https_port != 443 && (self.ssl_cert_path.is_some() || self.ssl_key_path.is_some()) {
            if self.ssl_cert_path.is_none() || self.ssl_key_path.is_none() {
                return Err(crate::error::AppError::ConfigError(
                    "Both SSL certificate and key must be provided".to_string()
                ));
            }
        }

        // Validate auth users
        if self.auth_enabled {
            for user in &self.auth_users {
                if user.username.is_empty() || user.password.is_empty() {
                    return Err(crate::error::AppError::ConfigError(
                        "Auth users must have username and password".to_string()
                    ));
                }
            }
        }

        // Validate log level
        let valid_log_levels = vec!["trace", "debug", "info", "warn", "error", "fatal"];
        if !valid_log_levels.contains(&self.log_level.as_str()) {
            return Err(crate::error::AppError::ConfigError(
                format!("Invalid log level: {}. Valid levels: {:?}", 
                       self.log_level, valid_log_levels)
            ));
        }

        Ok(())
    }

    pub fn generate_config_file(&self) -> Result<String, crate::error::AppError> {
        let mut config = String::new();

        // General settings
        config.push_str(&format!("logLevel: {}\n", self.log_level));
        config.push_str("logDestinations: [stdout]\n");

        if let Some(log_file) = &self.log_file {
            config.push_str(&format!("logFile: {}\n", log_file.display()));
        }

        // RTSP server
        config.push_str("\nrtsp:\n");
        config.push_str(&format!("  protocols: [tcp]\n"));
        config.push_str(&format!("  address: :{}\n", self.rtsp_port));

        if self.auth_enabled {
            config.push_str("  readUser: user\n");
            config.push_str("  readPass: pass\n");
        }

        // HTTP server
        config.push_str("\nhttp:\n");
        config.push_str(&format!("  address: :{}\n", self.http_port));

        // HTTPS server
        if self.https_port != 443 {
            config.push_str("\nhttps:\n");
            config.push_str(&format!("  address: :{}\n", self.https_port));
            
            if let (Some(cert_path), Some(key_path)) = (&self.ssl_cert_path, &self.ssl_key_path) {
                config.push_str(&format!("  certFile: {}\n", cert_path.display()));
                config.push_str(&format!("  keyFile: {}\n", key_path.display()));
            }
        }

        // WebRTC server
        config.push_str("\nwebrtc:\n");
        config.push_str(&format!("  address: :{}\n", self.webrtc_port));

        // HLS server
        config.push_str("\nhls:\n");
        config.push_str(&format!("  address: :{}\n", self.hls_port));
        config.push_str("  variant: mpegts\n");

        // RTMP server
        config.push_str("\nrtmp:\n");
        config.push_str(&format!("  address: :{}\n", self.rtmp_port));

        // Paths
        config.push_str("\npaths:\n");
        config.push_str("  all:\n");
        config.push_str("    source: publisher\n");
        config.push_str("    sourceOnDemand: no\n");

        config.push_str("\n  live_%:\n");
        config.push_str("    source: publisher\n");
        config.push_str("    sourceOnDemand: no\n");

        if let Some(record_dir) = &self.record_dir {
            config.push_str("\n  record_%:\n");
            config.push_str("    source: publisher\n");
            config.push_str("    sourceOnDemand: no\n");
            config.push_str("    record: yes\n");
            config.push_str(&format!("    recordPath: {}/%path.mp4\n", record_dir.display()));
        }

        // Authentication
        if self.auth_enabled {
            config.push_str("\nauth:\n");
            config.push_str("  internalUsers:\n");
            for user in &self.auth_users {
                config.push_str(&format!("    - user: {}\n", user.username));
                config.push_str(&format!("      pass: {}\n", user.password));
                config.push_str(&format!("      permissions: [{}]\n", user.permissions.join(", ")));
            }
        }

        Ok(config)
    }

    pub fn save_config_file(&self, path: &PathBuf) -> Result<(), crate::error::AppError> {
        let config_content = self.generate_config_file()?;
        std::fs::write(path, config_content)
            .map_err(|e| crate::error::AppError::IoError(e))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_default_config() {
        let config = MediaKitConfig::default();
        assert_eq!(config.rtsp_port, 554);
        assert_eq!(config.http_port, 8889);
        assert_eq!(config.https_port, 8888);
        assert_eq!(config.enabled, true);
        assert_eq!(config.auto_start, true);
    }

    #[test]
    fn test_url_generation() {
        let config = MediaKitConfig::default();
        assert_eq!(config.http_url(), "http://127.0.0.1:8889");
        assert_eq!(config.https_url(), "https://127.0.0.1:8888");
        assert_eq!(config.rtsp_url("live/test"), "rtsp://127.0.0.1:554/live/test");
        assert_eq!(config.webrtc_url(), "http://127.0.0.1:8887/webrtc");
        assert_eq!(config.hls_url("live/test"), "http://127.0.0.1:8889/live/test.m3u8");
        assert_eq!(config.rtmp_url("live/test"), "rtmp://127.0.0.1:1935/live/test");
    }

    #[test]
    fn test_config_validation() {
        let mut config = MediaKitConfig::default();
        
        // Valid config should pass
        assert!(config.validate().is_ok());

        // Invalid port should fail
        config.rtsp_port = 0;
        assert!(config.validate().is_err());
        config.rtsp_port = 554;

        // Port conflict should fail
        config.http_port = 554;
        assert!(config.validate().is_err());
        config.http_port = 8889;

        // Invalid SSL config should fail
        config.ssl_cert_path = Some(PathBuf::from("/path/to/cert"));
        assert!(config.validate().is_err());
        config.ssl_key_path = Some(PathBuf::from("/path/to/key"));
        assert!(config.validate().is_ok());

        // Invalid auth user should fail
        config.auth_enabled = true;
        config.auth_users.push(AuthUser {
            username: "".to_string(),
            password: "pass".to_string(),
            permissions: vec!["read".to_string()],
        });
        assert!(config.validate().is_err());

        // Invalid log level should fail
        config.auth_users.clear();
        config.log_level = "invalid".to_string();
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_config_file_generation() {
        let config = MediaKitConfig::default();
        let config_content = config.generate_config_file().unwrap();
        
        assert!(config_content.contains("logLevel: info"));
        assert!(config_content.contains("rtsp:"));
        assert!(config_content.contains("address: :554"));
        assert!(config_content.contains("http:"));
        assert!(config_content.contains("address: :8889"));
        assert!(config_content.contains("paths:"));
    }

    #[test]
    fn test_save_config_file() {
        let config = MediaKitConfig::default();
        let temp_dir = tempdir().unwrap();
        let config_path = temp_dir.path().join("mediamtx.yml");
        
        assert!(config.save_config_file(&config_path).is_ok());
        assert!(config_path.exists());
        
        let content = std::fs::read_to_string(&config_path).unwrap();
        assert!(content.contains("logLevel: info"));
    }
}
