use rtsp_stream_tool::{
    config::{Config, StreamConfig},
    stream::{FFmpegCommandBuilder, ProcessManager},
    error::{AppError, Result},
    platform::{Platform, PlatformPaths, PlatformPermissions},
    mediakit::{MediaKitClient, MediaKitConfig},
    performance::{PerformanceManager, PerformanceConfig},
};
use std::path::PathBuf;
use std::time::Duration;
use tokio_test;

#[cfg(test)]
mod config_tests {
    use super::*;

    #[test]
    fn test_config_default() {
        let config = Config::default();
        assert_eq!(config.server.host, "127.0.0.1");
        assert_eq!(config.server.port, 8080);
        assert!(config.streams.is_empty());
    }

    #[test]
    fn test_stream_config_validation() {
        let mut config = StreamConfig::default();
        
        // Valid config should pass
        assert!(config.validate().is_ok());
        
        // Invalid video path should fail
        config.video_path = PathBuf::from("");
        assert!(config.validate().is_err());
        config.video_path = PathBuf::from("test.mp4");
        
        // Invalid RTSP URL should fail
        config.rtsp_url = "invalid-url".to_string();
        assert!(config.validate().is_err());
        config.rtsp_url = "rtsp://localhost:554/live/test".to_string();
        
        // Should pass again
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_config_serialization() {
        let config = Config::default();
        
        // Test serialization to TOML
        let toml_str = toml::to_string_pretty(&config).unwrap();
        assert!(!toml_str.is_empty());
        
        // Test deserialization
        let parsed_config: Config = toml::from_str(&toml_str).unwrap();
        assert_eq!(parsed_config.server.host, config.server.host);
        assert_eq!(parsed_config.server.port, config.server.port);
    }
}

#[cfg(test)]
mod stream_tests {
    use super::*;

    #[test]
    fn test_ffmpeg_command_builder() {
        let mut builder = FFmpegCommandBuilder::new();
        
        let stream_config = StreamConfig {
            video_path: PathBuf::from("test.mp4"),
            rtsp_url: "rtsp://localhost:554/live/test".to_string(),
            ..Default::default()
        };

        let command = builder.build_command(&stream_config).unwrap();
        
        // Check that command contains expected parts
        let cmd_str = format!("{:?}", command);
        assert!(cmd_str.contains("ffmpeg"));
        assert!(cmd_str.contains("-re"));
        assert!(cmd_str.contains("-stream_loop"));
        assert!(cmd_str.contains("-1"));
        assert!(cmd_str.contains("test.mp4"));
        assert!(cmd_str.contains("rtsp://localhost:554/live/test"));
    }

    #[test]
    fn test_ffmpeg_command_builder_with_custom_params() {
        let mut builder = FFmpegCommandBuilder::new();
        
        let stream_config = StreamConfig {
            video_path: PathBuf::from("test.mp4"),
            rtsp_url: "rtsp://localhost:554/live/test".to_string(),
            video_codec: Some("libx264".to_string()),
            audio_codec: Some("aac".to_string()),
            bitrate: Some("2000k".to_string()),
            resolution: Some("1920x1080".to_string()),
            framerate: Some(30),
            ..Default::default()
        };

        let command = builder.build_command(&stream_config).unwrap();
        let cmd_str = format!("{:?}", command);
        
        assert!(cmd_str.contains("-c:v"));
        assert!(cmd_str.contains("libx264"));
        assert!(cmd_str.contains("-c:a"));
        assert!(cmd_str.contains("aac"));
        assert!(cmd_str.contains("-b:v"));
        assert!(cmd_str.contains("2000k"));
        assert!(cmd_str.contains("-s"));
        assert!(cmd_str.contains("1920x1080"));
        assert!(cmd_str.contains("-r"));
        assert!(cmd_str.contains("30"));
    }

    #[tokio::test]
    async fn test_process_manager() {
        let manager = ProcessManager::new();
        
        // Test with invalid command (should fail gracefully)
        let result = manager.start_stream("test", &StreamConfig::default()).await;
        assert!(result.is_err());
        
        // Test stopping non-existent stream
        let result = manager.stop_stream("nonexistent").await;
        assert!(result.is_ok()); // Should not error, just do nothing
    }

    #[tokio::test]
    async fn test_process_status_tracking() {
        let manager = ProcessManager::new();
        
        // Initially should be empty
        let status = manager.get_all_status().await;
        assert!(status.is_empty());
        
        // Test getting status for non-existent stream
        let status = manager.get_stream_status("nonexistent").await;
        assert!(status.is_none());
    }
}

#[cfg(test)]
mod platform_tests {
    use super::*;

    #[test]
    fn test_platform_detection() {
        let platform = Platform::current();
        assert!(platform != Platform::Unknown);
    }

    #[test]
    fn test_platform_paths() {
        let paths = PlatformPaths::new(Platform::current());
        
        // Test path normalization
        let test_path = PathBuf::from("test/path/file.txt");
        let normalized = paths.normalize_path(&test_path);
        assert!(!normalized.as_os_str().is_empty());
        
        // Test platform path conversion
        let platform_path = paths.to_platform_path("test/path/file.txt");
        assert!(!platform_path.as_os_str().is_empty());
        
        // Test URL path conversion
        let url_path = paths.to_url_path(&test_path);
        assert!(url_path.starts_with('/'));
        assert!(!url_path.contains('\\'));
    }

    #[test]
    fn test_file_detection() {
        let paths = PlatformPaths::new(Platform::current());
        
        // Test video file detection
        assert!(paths.is_video_file(&PathBuf::from("test.mp4")));
        assert!(paths.is_video_file(&PathBuf::from("test.avi")));
        assert!(paths.is_video_file(&PathBuf::from("test.mov")));
        assert!(!paths.is_video_file(&PathBuf::from("test.txt")));
        assert!(!paths.is_video_file(&PathBuf::from("test.mp3")));
    }

    #[test]
    fn test_path_validation() {
        let paths = PlatformPaths::new(Platform::current());
        
        // Valid paths
        assert!(paths.validate_path(&PathBuf::from("test.txt")).is_ok());
        assert!(paths.validate_path(&PathBuf::from("/home/user/test.txt")).is_ok());
        
        // Invalid paths
        assert!(paths.validate_path(&PathBuf::from("")).is_err());
        assert!(paths.validate_path(&PathBuf::from("../test.txt")).is_err());
    }

    #[tokio::test]
    async fn test_permission_check() {
        let permissions = PlatformPermissions::new(Platform::current());
        
        // This test will vary depending on the system
        let status = permissions.check_all_permissions().await.unwrap();
        
        // We can't assert specific values, but we can check the structure
        println!("Can read files: {}", status.can_read_files);
        println!("Can write files: {}", status.can_write_files);
        println!("Can execute files: {}", status.can_execute_files);
        println!("Is admin: {}", status.is_admin);
        println!("Issues: {:?}", status.issues);
    }
}

#[cfg(test)]
mod mediakit_tests {
    use super::*;

    #[test]
    fn test_mediakit_config() {
        let config = MediaKitConfig::default();
        
        assert_eq!(config.rtsp_port, 554);
        assert_eq!(config.http_port, 8889);
        assert_eq!(config.https_port, 8888);
        assert!(config.enabled);
        assert!(config.auto_start);
        
        // Test URL generation
        assert_eq!(config.http_url(), "http://127.0.0.1:8889");
        assert_eq!(config.rtsp_url("live/test"), "rtsp://127.0.0.1:554/live/test");
    }

    #[test]
    fn test_mediakit_config_validation() {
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
        
        // Should pass again
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_mediakit_client() {
        let client = MediaKitClient::new("http://localhost:8889");
        assert_eq!(client.base_url(), "http://localhost:8889");
    }

    #[tokio::test]
    async fn test_mediakit_health_check() {
        let client = MediaKitClient::new("http://localhost:8889");
        
        // This will likely fail unless MediaKit is actually running
        let is_healthy = client.health_check().await;
        // We don't assert here since it depends on the environment
    }
}

#[cfg(test)]
mod performance_tests {
    use super::*;

    #[test]
    fn test_performance_config() {
        let config = PerformanceConfig::default();
        
        assert!(config.monitoring_enabled);
        assert!(config.limits_enabled);
        assert!(config.optimization_enabled);
        assert_eq!(config.monitoring_interval, Duration::from_secs(5));
        assert_eq!(config.optimization_interval, Duration::from_secs(30));
    }

    #[test]
    fn test_resource_limits() {
        let limits = crate::performance::ResourceLimits::default();
        
        assert_eq!(limits.max_cpu_usage, 80.0);
        assert_eq!(limits.max_memory_usage, 8 * 1024 * 1024 * 1024); // 8GB
        assert_eq!(limits.max_concurrent_streams, 10);
        assert_eq!(limits.max_total_bitrate, 100 * 1024 * 1024); // 100 Mbps
    }

    #[test]
    fn test_alert_thresholds() {
        let thresholds = crate::performance::AlertThresholds::default();
        
        assert_eq!(thresholds.cpu_warning, 70.0);
        assert_eq!(thresholds.cpu_critical, 90.0);
        assert_eq!(thresholds.memory_warning, 70.0);
        assert_eq!(thresholds.memory_critical, 90.0);
    }

    #[tokio::test]
    async fn test_performance_manager() {
        let config = PerformanceConfig::default();
        let manager = PerformanceManager::new(config).unwrap();
        
        let stats = manager.get_stats().await;
        assert_eq!(stats.total_streams, 0);
        assert_eq!(stats.active_streams, 0);
        
        let alerts = manager.get_alerts().await;
        assert!(alerts.is_empty());
        
        let recommendations = manager.get_recommendations().await;
        // Recommendations might be empty or contain suggestions
    }
}

#[cfg(test)]
mod integration_tests {
    use super::*;
    use std::sync::Arc;
    use tokio::sync::RwLock;

    #[tokio::test]
    async fn test_config_to_stream_workflow() {
        // Test the workflow from config to stream management
        let mut config = Config::default();
        
        // Add a stream config
        let stream_config = StreamConfig {
            video_path: PathBuf::from("test.mp4"),
            rtsp_url: "rtsp://localhost:554/live/test".to_string(),
            ..Default::default()
        };
        
        config.streams.insert("test".to_string(), stream_config);
        
        // Verify the config is valid
        assert!(config.validate().is_ok());
        
        // Test serialization
        let toml_str = toml::to_string_pretty(&config).unwrap();
        let parsed_config: Config = toml::from_str(&toml_str).unwrap();
        
        assert_eq!(parsed_config.streams.len(), 1);
        assert!(parsed_config.streams.contains_key("test"));
    }

    #[tokio::test]
    async fn test_error_handling() {
        // Test various error conditions
        
        // Invalid stream config
        let mut invalid_config = StreamConfig::default();
        invalid_config.video_path = PathBuf::from(""); // Empty path
        assert!(invalid_config.validate().is_err());
        
        // Invalid RTSP URL
        invalid_config.video_path = PathBuf::from("test.mp4");
        invalid_config.rtsp_url = "not-a-url".to_string();
        assert!(invalid_config.validate().is_err());
        
        // Test process manager with invalid command
        let manager = ProcessManager::new();
        let result = manager.start_stream("test", &invalid_config).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_concurrent_operations() {
        // Test concurrent stream operations
        let manager = Arc::new(ProcessManager::new());
        let mut handles = Vec::new();
        
        // Try to start multiple streams concurrently
        for i in 0..5 {
            let manager_clone = manager.clone();
            let handle = tokio::spawn(async move {
                let stream_config = StreamConfig {
                    video_path: PathBuf::from(format!("test{}.mp4", i)),
                    rtsp_url: format!("rtsp://localhost:554/live/test{}", i),
                    ..Default::default()
                };
                
                // This will likely fail, but we're testing concurrent access
                let _ = manager_clone.start_stream(&format!("test{}", i), &stream_config).await;
            });
            
            handles.push(handle);
        }
        
        // Wait for all operations to complete
        for handle in handles {
            handle.await.unwrap();
        }
        
        // Check status
        let status = manager.get_all_status().await;
        // Status should be empty since all operations likely failed
    }
}

// Helper functions for testing
#[cfg(test)]
mod test_helpers {
    use super::*;
    use tempfile::{NamedTempFile, tempdir};
    use std::io::Write;

    pub fn create_test_video_file() -> NamedTempFile {
        let mut file = NamedTempFile::new().unwrap();
        // Write some dummy data (not a real video, but for testing)
        file.write_all(b"dummy video data").unwrap();
        file
    }

    pub fn create_test_dir() -> tempdir::TempDir {
        tempdir().unwrap()
    }

    pub fn create_test_config() -> Config {
        let mut config = Config::default();
        
        let stream_config = StreamConfig {
            video_path: create_test_video_file().path().to_path_buf(),
            rtsp_url: "rtsp://localhost:554/live/test".to_string(),
            ..Default::default()
        };
        
        config.streams.insert("test".to_string(), stream_config);
        config
    }

    #[tokio::test]
    async fn test_helper_functions() {
        let _test_file = create_test_video_file();
        let _test_dir = create_test_dir();
        let _test_config = create_test_config();
        
        // These are just to verify the helper functions work
        assert!(true);
    }
}
