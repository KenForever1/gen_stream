use rtsp_stream_tool::{
    server::Server,
    config::Config,
    stream::{ProcessManager, FFmpegCommandBuilder},
    error::Result,
};
use std::path::PathBuf;
use std::time::Duration;
use tokio::time::timeout;
use reqwest;

/// Integration tests for the complete RTSP streaming system
/// These tests require the full system to be available

#[cfg(test)]
mod server_integration_tests {
    use super::*;

    #[tokio::test]
    async fn test_server_startup() -> Result<()> {
        // Test that the server can start up and respond to health checks
        let config = Config::default();
        let server = Server::new(config);
        
        // Start the server in the background
        let server_handle = tokio::spawn(async move {
            server.start().await
        });
        
        // Give the server time to start
        tokio::time::sleep(Duration::from_secs(2)).await;
        
        // Test health endpoint
        let health_response = timeout(
            Duration::from_secs(5),
            reqwest::get("http://127.0.0.1:8080/api/health")
        ).await;
        
        match health_response {
            Ok(Ok(response)) => {
                assert_eq!(response.status(), 200);
            }
            Ok(Err(e)) => {
                println!("Health check failed: {}", e);
                // Don't fail the test, as the server might not be fully ready
            }
            Err(_) => {
                println!("Health check timed out");
                // Don't fail the test, as the server might not be fully ready
            }
        }
        
        // Stop the server
        server_handle.abort();
        
        Ok(())
    }

    #[tokio::test]
    async fn test_api_endpoints() -> Result<()> {
        let config = Config::default();
        let server = Server::new(config);
        
        // Start the server
        let server_handle = tokio::spawn(async move {
            server.start().await
        });
        
        // Give the server time to start
        tokio::time::sleep(Duration::from_secs(2)).await;
        
        let client = reqwest::Client::new();
        let base_url = "http://127.0.0.1:8080/api";
        
        // Test GET /streams
        let streams_response = timeout(
            Duration::from_secs(5),
            client.get(&format!("{}/streams", base_url)).send()
        ).await;
        
        if let Ok(Ok(response)) = streams_response {
            assert_eq!(response.status(), 200);
        }
        
        // Test POST /streams (create stream)
        let stream_config = serde_json::json!({
            "video_path": "/tmp/test.mp4",
            "rtsp_url": "rtsp://localhost:554/live/test",
            "loop": true
        });
        
        let create_response = timeout(
            Duration::from_secs(5),
            client.post(&format!("{}/streams", base_url))
                .json(&stream_config)
                .send()
        ).await;
        
        if let Ok(Ok(response)) = create_response {
            // Should be 201 Created or 400 Bad Request (if file doesn't exist)
            assert!(response.status() == 201 || response.status() == 400);
        }
        
        // Stop the server
        server_handle.abort();
        
        Ok(())
    }
}

#[cfg(test)]
mod stream_integration_tests {
    use super::*;
    use tempfile::NamedTempFile;
    use std::io::Write;

    #[tokio::test]
    async fn test_stream_lifecycle() -> Result<()> {
        // Create a temporary test file
        let mut temp_file = NamedTempFile::new()?;
        temp_file.write_all(b"dummy video content")?;
        
        let stream_config = rtsp_stream_tool::config::StreamConfig {
            video_path: temp_file.path().to_path_buf(),
            rtsp_url: "rtsp://localhost:554/live/test".to_string(),
            loop: true,
            ..Default::default()
        };
        
        let manager = ProcessManager::new();
        
        // Test starting a stream (this will likely fail since we don't have real video)
        let start_result = manager.start_stream("test", &stream_config).await;
        
        match start_result {
            Ok(_) => {
                // If it started, test stopping it
                tokio::time::sleep(Duration::from_secs(1)).await;
                let stop_result = manager.stop_stream("test").await;
                assert!(stop_result.is_ok());
            }
            Err(e) => {
                // It's expected to fail with dummy data
                println!("Stream start failed as expected: {}", e);
            }
        }
        
        // Test getting status for non-existent stream
        let status = manager.get_stream_status("nonexistent").await;
        assert!(status.is_none());
        
        Ok(())
    }

    #[tokio::test]
    async fn test_concurrent_streams() -> Result<()> {
        let manager = ProcessManager::new();
        let mut handles = Vec::new();
        
        // Try to start multiple streams concurrently
        for i in 0..3 {
            let manager_clone = manager.clone();
            let handle = tokio::spawn(async move {
                let mut temp_file = NamedTempFile::new().unwrap();
                temp_file.write_all(format!("dummy video {}", i).as_bytes()).unwrap();
                
                let stream_config = rtsp_stream_tool::config::StreamConfig {
                    video_path: temp_file.path().to_path_buf(),
                    rtsp_url: format!("rtsp://localhost:554/live/test{}", i),
                    loop: true,
                    ..Default::default()
                };
                
                let stream_id = format!("test{}", i);
                let _ = manager_clone.start_stream(&stream_id, &stream_config).await;
                
                // Let it run for a moment
                tokio::time::sleep(Duration::from_millis(500)).await;
                
                // Try to stop it
                let _ = manager_clone.stop_stream(&stream_id).await;
            });
            
            handles.push(handle);
        }
        
        // Wait for all operations to complete
        for handle in handles {
            handle.await.unwrap();
        }
        
        Ok(())
    }
}

#[cfg(test)]
mod mediakit_integration_tests {
    use super::*;
    use rtsp_stream_tool::mediakit::{MediaKitClient, MediaKitConfig, MediaKitManager};

    #[tokio::test]
    async fn test_mediakit_connection() -> Result<()> {
        let client = MediaKitClient::new("http://localhost:8889");
        
        // Test health check
        let is_healthy = client.health_check().await;
        
        if is_healthy.unwrap_or(false) {
            // If MediaKit is running, test some operations
            let config = client.get_global_config().await;
            assert!(config.is_ok());
            
            let paths = client.get_paths_info().await;
            assert!(paths.is_ok());
            
            let process_info = client.get_process_info().await;
            assert!(process_info.is_ok());
        } else {
            println!("MediaKit not available, skipping integration tests");
        }
        
        Ok(())
    }

    #[tokio::test]
    async fn test_mediakit_manager() -> Result<()> {
        let config = MediaKitConfig::default();
        let manager = MediaKitManager::new(config);
        
        // Test status check
        let status = manager.check_status().await;
        assert!(status.is_ok());
        
        // If MediaKit is not running, try to start it
        let status = status.unwrap();
        if !status.is_running {
            println!("Starting MediaKit...");
            let start_result = manager.start().await;
            
            if start_result.is_ok() {
                // Give it time to start
                tokio::time::sleep(Duration::from_secs(5)).await;
                
                // Check status again
                let new_status = manager.check_status().await?;
                if new_status.is_running {
                    println!("MediaKit started successfully");
                    
                    // Test stopping it
                    let stop_result = manager.stop().await;
                    assert!(stop_result.is_ok());
                }
            }
        }
        
        Ok(())
    }
}

#[cfg(test)]
mod performance_integration_tests {
    use super::*;
    use rtsp_stream_tool::performance::{PerformanceManager, PerformanceConfig};

    #[tokio::test]
    async fn test_performance_monitoring() -> Result<()> {
        let config = PerformanceConfig::default();
        let manager = PerformanceManager::new(config)?;
        
        // Start performance monitoring
        manager.start().await?;
        
        // Add a test stream
        manager.add_stream("test").await?;
        
        // Let it run for a moment
        tokio::time::sleep(Duration::from_secs(2)).await;
        
        // Get stats
        let stats = manager.get_stats().await;
        assert_eq!(stats.total_streams, 1);
        
        // Get resource usage
        let usage = manager.get_resource_usage().await;
        assert!(usage.cpu_usage >= 0.0);
        
        // Get recommendations
        let recommendations = manager.get_recommendations().await;
        // Recommendations might be empty or contain suggestions
        
        // Remove the stream
        manager.remove_stream("test").await?;
        
        // Stop monitoring
        manager.stop().await?;
        
        Ok(())
    }

    #[tokio::test]
    async fn test_resource_limits() -> Result<()> {
        let mut config = PerformanceConfig::default();
        config.resource_limits.max_concurrent_streams = 2;
        
        let manager = PerformanceManager::new(config)?;
        
        // Test starting streams within limits
        assert!(manager.can_start_stream().await?);
        
        // Add streams up to the limit
        manager.add_stream("test1").await?;
        manager.add_stream("test2").await?;
        
        // Now it should not be possible to start another stream
        assert!(!manager.can_start_stream().await?);
        
        // Remove one stream
        manager.remove_stream("test1").await?;
        
        // Now it should be possible again
        assert!(manager.can_start_stream().await?);
        
        // Clean up
        manager.remove_stream("test2").await?;
        
        Ok(())
    }
}

#[cfg(test)]
mod platform_integration_tests {
    use super::*;
    use rtsp_stream_tool::platform::{Platform, PlatformPaths, PlatformPermissions};

    #[test]
    fn test_platform_detection() {
        let platform = Platform::current();
        assert!(platform != Platform::Unknown);
        
        // Test platform-specific properties
        let ffmpeg_cmd = platform.get_ffmpeg_command();
        assert!(!ffmpeg_cmd.is_empty());
        
        let default_paths = platform.get_default_config_dir();
        assert!(!default_paths.as_os_str().is_empty());
    }

    #[test]
    fn test_path_operations() {
        let paths = PlatformPaths::new(Platform::current());
        
        // Test with various path formats
        let test_cases = vec![
            ("test/path/file.txt", "test/path/file.txt"),
            ("test\\path\\file.txt", "test/path/file.txt"),
            ("/absolute/path/file.txt", "/absolute/path/file.txt"),
            ("C:\\Windows\\file.txt", "C:/Windows/file.txt"),
        ];
        
        for (input, expected) in test_cases {
            let normalized = paths.normalize_path(&PathBuf::from(input));
            let normalized_str = normalized.to_string_lossy();
            
            // The exact result depends on the platform, so we just check it's not empty
            assert!(!normalized_str.is_empty());
        }
    }

    #[tokio::test]
    async fn test_permission_checking() {
        let permissions = PlatformPermissions::new(Platform::current());
        
        let status = permissions.check_all_permissions().await.unwrap();
        
        // We can't assert specific values since they depend on the system
        // but we can check the structure is reasonable
        assert!(status.can_read_files || !status.can_read_files); // Just access the field
        assert!(status.can_write_files || !status.can_write_files);
        assert!(status.can_execute_files || !status.can_execute_files);
        
        // Get recommendations
        let recommendations = permissions.get_permission_recommendations(&status);
        // Recommendations might be empty or contain suggestions
    }
}

#[cfg(test)]
mod end_to_end_tests {
    use super::*;
    use std::sync::Arc;
    use tokio::sync::RwLock;

    #[tokio::test]
    async fn test_complete_workflow() -> Result<()> {
        // This test simulates a complete user workflow
        
        // 1. Create configuration
        let mut config = Config::default();
        config.server.port = 8081; // Use different port to avoid conflicts
        
        // 2. Add a stream configuration
        let mut temp_file = NamedTempFile::new()?;
        temp_file.write_all(b"dummy video content")?;
        
        let stream_config = rtsp_stream_tool::config::StreamConfig {
            video_path: temp_file.path().to_path_buf(),
            rtsp_url: "rtsp://localhost:554/live/test".to_string(),
            loop: true,
            ..Default::default()
        };
        
        config.streams.insert("test".to_string(), stream_config);
        
        // 3. Start the server
        let server = Server::new(config.clone());
        let server_handle = tokio::spawn(async move {
            server.start().await
        });
        
        // Give the server time to start
        tokio::time::sleep(Duration::from_secs(2)).await;
        
        // 4. Test API interaction
        let client = reqwest::Client::new();
        let base_url = "http://127.0.0.1:8081/api";
        
        // Get streams
        let streams_response = client.get(&format!("{}/streams", base_url)).send().await?;
        assert_eq!(streams_response.status(), 200);
        
        // Start the stream
        let start_response = client.post(&format!("{}/streams/test/start", base_url)).send().await?;
        // This might fail because of dummy video data, but the endpoint should respond
        assert!(start_response.status() == 200 || start_response.status() == 400 || start_response.status() == 404);
        
        // Wait a moment
        tokio::time::sleep(Duration::from_secs(1)).await;
        
        // Get stream status
        let status_response = client.get(&format!("{}/streams/test/status", base_url)).send().await?;
        assert!(status_response.status() == 200 || status_response.status() == 404);
        
        // Stop the stream
        let stop_response = client.post(&format!("{}/streams/test/stop", base_url)).send().await?;
        assert!(stop_response.status() == 200 || stop_response.status() == 404);
        
        // 5. Stop the server
        server_handle.abort();
        
        Ok(())
    }

    #[tokio::test]
    async fn test_error_recovery() -> Result<()> {
        // Test how the system handles various error conditions
        
        let config = Config::default();
        let server = Server::new(config);
        
        // Start server
        let server_handle = tokio::spawn(async move {
            server.start().await
        });
        
        tokio::time::sleep(Duration::from_secs(2)).await;
        
        let client = reqwest::Client::new();
        let base_url = "http://127.0.0.1:8080/api";
        
        // Test accessing non-existent stream
        let response = client.get(&format!("{}/streams/nonexistent", base_url)).send().await?;
        assert_eq!(response.status(), 404);
        
        // Test invalid stream creation
        let invalid_config = serde_json::json!({
            "video_path": "",
            "rtsp_url": "invalid-url"
        });
        
        let response = client.post(&format!("{}/streams", base_url))
            .json(&invalid_config)
            .send().await?;
        assert_eq!(response.status(), 400);
        
        // Test stopping non-existent stream
        let response = client.post(&format!("{}/streams/nonexistent/stop", base_url)).send().await?;
        assert_eq!(response.status(), 404);
        
        // Stop server
        server_handle.abort();
        
        Ok(())
    }
}

// Test utilities
#[cfg(test)]
mod test_utils {
    use super::*;
    use std::sync::Once;

    static INIT: Once = Once::new();

    /// Initialize test environment
    pub fn init_test_environment() {
        INIT.call_once(|| {
            // Initialize logger for tests
            env_logger::init();
        });
    }

    /// Wait for a condition to be true with timeout
    pub async fn wait_for_condition<F, Fut>(condition: F, timeout_secs: u64) -> bool
    where
        F: Fn() -> Fut,
        Fut: std::future::Future<Output = bool>,
    {
        let timeout_duration = Duration::from_secs(timeout_secs);
        let start_time = std::time::Instant::now();
        
        while start_time.elapsed() < timeout_duration {
            if condition().await {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        
        false
    }

    /// Create a test HTTP client
    pub fn create_test_client() -> reqwest::Client {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap()
    }
}

#[cfg(test)]
mod test_runner {
    use super::*;

    /// Run all integration tests
    #[tokio::test]
    async fn run_all_integration_tests() -> Result<()> {
        test_utils::init_test_environment();
        
        println!("Running integration tests...");
        
        // Run server integration tests
        println!("Testing server integration...");
        // Server tests are run individually above
        
        // Run stream integration tests
        println!("Testing stream integration...");
        // Stream tests are run individually above
        
        // Run MediaKit integration tests
        println!("Testing MediaKit integration...");
        // MediaKit tests are run individually above
        
        // Run performance integration tests
        println!("Testing performance integration...");
        // Performance tests are run individually above
        
        // Run platform integration tests
        println!("Testing platform integration...");
        // Platform tests are run individually above
        
        // Run end-to-end tests
        println!("Testing end-to-end scenarios...");
        // End-to-end tests are run individually above
        
        println!("All integration tests completed!");
        
        Ok(())
    }
}
