use std::collections::HashSet;
use std::sync::{Arc, RwLock};
use log::{debug, info, warn};
use crate::error::{AppError, Result};
use crate::mediakit::{MediaKitClient, MediaKitConfig};

pub struct RtspAddressAllocator {
    client: MediaKitClient,
    config: MediaKitConfig,
    allocated_paths: Arc<RwLock<HashSet<String>>>,
    path_prefix: String,
}

impl RtspAddressAllocator {
    pub fn new(client: MediaKitClient, config: MediaKitConfig) -> Self {
        Self {
            client,
            config,
            allocated_paths: Arc::new(RwLock::new(HashSet::new())),
            path_prefix: "live".to_string(),
        }
    }

    pub fn with_prefix(mut self, prefix: &str) -> Self {
        self.path_prefix = prefix.to_string();
        self
    }

    /// Allocate a new RTSP path
    pub async fn allocate_path(&self, suggested_name: Option<&str>) -> Result<String> {
        let path = if let Some(name) = suggested_name {
            self.sanitize_path_name(name)
        } else {
            self.generate_unique_path().await?
        };

        // Ensure the path is unique
        let unique_path = self.ensure_unique_path(path).await?;
        
        // Mark as allocated
        {
            let mut allocated = self.allocated_paths.write().unwrap();
            allocated.insert(unique_path.clone());
        }

        debug!("Allocated RTSP path: {}", unique_path);
        Ok(unique_path)
    }

    /// Deallocate an RTSP path
    pub fn deallocate_path(&self, path: &str) {
        let mut allocated = self.allocated_paths.write().unwrap();
        allocated.remove(path);
        debug!("Deallocated RTSP path: {}", path);
    }

    /// Check if a path is allocated
    pub fn is_path_allocated(&self, path: &str) -> bool {
        let allocated = self.allocated_paths.read().unwrap();
        allocated.contains(path)
    }

    /// Validate an RTSP URL
    pub fn validate_rtsp_url(&self, url: &str) -> Result<()> {
        // Check if it's a valid RTSP URL
        if !url.starts_with("rtsp://") {
            return Err(AppError::ValidationError("URL must start with rtsp://".to_string()));
        }

        // Parse the URL
        let parsed_url = url::Url::parse(url)
            .map_err(|e| AppError::ValidationError(format!("Invalid RTSP URL: {}", e)))?;

        // Check scheme
        if parsed_url.scheme() != "rtsp" {
            return Err(AppError::ValidationError("URL scheme must be rtsp".to_string()));
        }

        // Check host
        let host = parsed_url.host_str().unwrap_or("localhost");
        if host != "127.0.0.1" && host != "localhost" {
            warn!("RTSP URL uses external host: {}", host);
        }

        // Check port
        let port = parsed_url.port().unwrap_or(554);
        if port != self.config.rtsp_port {
            return Err(AppError::ValidationError(format!(
                "RTSP port must be {}, got {}", 
                self.config.rtsp_port, 
                port
            )));
        }

        // Check path
        let path = parsed_url.path();
        if path.is_empty() || path == "/" {
            return Err(AppError::ValidationError("RTSP URL must have a path".to_string()));
        }

        // Remove leading slash
        let path = path.trim_start_matches('/');
        if path.is_empty() {
            return Err(AppError::ValidationError("RTSP path cannot be empty".to_string()));
        }

        // Validate path characters
        if !self.is_valid_path_name(path) {
            return Err(AppError::ValidationError(
                "RTSP path contains invalid characters. Use only letters, numbers, hyphens, and underscores".to_string()
            ));
        }

        Ok(())
    }

    /// Extract path from RTSP URL
    pub fn extract_path_from_url(&self, url: &str) -> Result<String> {
        self.validate_rtsp_url(url)?;
        
        let parsed_url = url::Url::parse(url)?;
        let path = parsed_url.path().trim_start_matches('/');
        Ok(path.to_string())
    }

    /// Get full RTSP URL for a path
    pub fn get_rtsp_url(&self, path: &str) -> String {
        self.config.rtsp_url(path)
    }

    /// Check if a path exists in MediaKit
    pub async fn path_exists(&self, path: &str) -> Result<bool> {
        match self.client.get_path_info(path).await {
            Ok(Some(_)) => Ok(true),
            Ok(None) => Ok(false),
            Err(_) => {
                // If we can't connect, assume the path doesn't exist
                Ok(false)
            }
        }
    }

    /// Create a path in MediaKit
    pub async fn create_path(&self, path: &str) -> Result<()> {
        debug!("Creating MediaKit path: {}", path);

        let path_config = serde_json::json!({
            "source": "publisher",
            "sourceOnDemand": false
        });

        self.client.add_path(path, &path_config).await?;
        info!("Created MediaKit path: {}", path);
        Ok(())
    }

    /// Delete a path from MediaKit
    pub async fn delete_path(&self, path: &str) -> Result<()> {
        debug!("Deleting MediaKit path: {}", path);
        self.client.remove_path(path).await?;
        info!("Deleted MediaKit path: {}", path);
        Ok(())
    }

    /// Get all existing paths from MediaKit
    pub async fn get_existing_paths(&self) -> Result<Vec<String>> {
        let paths_info = self.client.get_paths_info().await?;
        let paths: Vec<String> = paths_info.keys().cloned().collect();
        Ok(paths)
    }

    /// Synchronize allocated paths with MediaKit
    pub async fn sync_paths(&self) -> Result<()> {
        debug!("Synchronizing allocated paths with MediaKit");

        let existing_paths = self.get_existing_paths().await?;
        let allocated_paths = self.allocated_paths.read().unwrap().clone();

        // Create paths that are allocated but don't exist in MediaKit
        for path in &allocated_paths {
            if !existing_paths.contains(path) {
                if let Err(e) = self.create_path(path).await {
                    warn!("Failed to create path {}: {}", path, e);
                }
            }
        }

        // Remove paths that exist in MediaKit but are not allocated
        for path in existing_paths {
            if !allocated_paths.contains(&path) {
                if let Err(e) = self.delete_path(&path).await {
                    warn!("Failed to remove path {}: {}", path, e);
                }
            }
        }

        debug!("Path synchronization completed");
        Ok(())
    }

    /// Generate a unique path name
    async fn generate_unique_path(&self) -> Result<String> {
        let mut counter = 1;
        loop {
            let path = format!("{}_{:03}", self.path_prefix, counter);
            
            if !self.path_exists(&path).await? && !self.is_path_allocated(&path) {
                return Ok(path);
            }
            
            counter += 1;
            
            // Prevent infinite loop
            if counter > 9999 {
                return Err(AppError::ConfigError("Unable to generate unique path name".to_string()));
            }
        }
    }

    /// Ensure path is unique by adding suffix if needed
    async fn ensure_unique_path(&self, base_path: String) -> Result<String> {
        let mut path = base_path;
        let mut counter = 1;

        while self.path_exists(&path).await? || self.is_path_allocated(&path) {
            path = format!("{}_{}", base_path, counter);
            counter += 1;

            // Prevent infinite loop
            if counter > 9999 {
                return Err(AppError::ConfigError(
                    format!("Unable to generate unique path for base: {}", base_path)
                ));
            }
        }

        Ok(path)
    }

    /// Sanitize path name
    fn sanitize_path_name(&self, name: &str) -> String {
        // Convert to lowercase and replace spaces with underscores
        let sanitized = name
            .to_lowercase()
            .replace(' ', "_")
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
            .collect::<String>();

        // Remove leading/trailing underscores and hyphens
        let sanitized = sanitized.trim_matches('_').trim_matches('-').to_string();

        // If empty, use default
        if sanitized.is_empty() {
            format!("{}_stream", self.path_prefix)
        } else {
            sanitized
        }
    }

    /// Check if path name is valid
    fn is_valid_path_name(&self, name: &str) -> bool {
        if name.is_empty() || name.len() > 100 {
            return false;
        }

        // Check for valid characters (alphanumeric, underscore, hyphen)
        name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-')
    }

    /// Get path statistics
    pub fn get_stats(&self) -> RtspStats {
        let allocated = self.allocated_paths.read().unwrap();
        RtspStats {
            allocated_paths: allocated.len(),
            path_prefix: self.path_prefix.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RtspStats {
    pub allocated_paths: usize,
    pub path_prefix: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mediakit::config::MediaKitConfig;

    #[test]
    fn test_path_sanitization() {
        let config = MediaKitConfig::default();
        let client = MediaKitClient::new("http://localhost:8889");
        let allocator = RtspAddressAllocator::new(client, config);

        assert_eq!(allocator.sanitize_path_name("Test Stream"), "test_stream");
        assert_eq!(allocator.sanitize_path_name("Test@Stream#123"), "teststream123");
        assert_eq!(allocator.sanitize_path_name(""), "live_stream");
        assert_eq!(allocator.sanitize_path_name("___"), "live_stream");
    }

    #[test]
    fn test_rtsp_url_validation() {
        let config = MediaKitConfig::default();
        let client = MediaKitClient::new("http://localhost:8889");
        let allocator = RtspAddressAllocator::new(client, config);

        // Valid URLs
        assert!(allocator.validate_rtsp_url("rtsp://127.0.0.1:554/live/test").is_ok());
        assert!(allocator.validate_rtsp_url("rtsp://localhost:554/live/test").is_ok());
        assert!(allocator.validate_rtsp_url("rtsp://127.0.0.1/live/test").is_ok()); // default port

        // Invalid URLs
        assert!(allocator.validate_rtsp_url("http://127.0.0.1:554/live/test").is_err());
        assert!(allocator.validate_rtsp_url("rtsp://127.0.0.1:8080/live/test").is_err()); // wrong port
        assert!(allocator.validate_rtsp_url("rtsp://127.0.0.1:554/").is_err()); // empty path
        assert!(allocator.validate_rtsp_url("rtsp://127.0.0.1:554").is_err()); // no path
    }

    #[test]
    fn test_path_extraction() {
        let config = MediaKitConfig::default();
        let client = MediaKitClient::new("http://localhost:8889");
        let allocator = RtspAddressAllocator::new(client, config);

        assert_eq!(
            allocator.extract_path_from_url("rtsp://127.0.0.1:554/live/test").unwrap(),
            "live/test"
        );
        assert_eq!(
            allocator.extract_path_from_url("rtsp://127.0.0.1:554/live").unwrap(),
            "live"
        );
    }

    #[test]
    fn test_path_name_validation() {
        let config = MediaKitConfig::default();
        let client = MediaKitClient::new("http://localhost:8889");
        let allocator = RtspAddressAllocator::new(client, config);

        assert!(allocator.is_valid_path_name("live_test"));
        assert!(allocator.is_valid_path_name("live-test"));
        assert!(allocator.is_valid_path_name("live123"));
        assert!(!allocator.is_valid_path_name("live@test"));
        assert!(!allocator.is_valid_path_name(""));
        assert!(!allocator.is_valid_path_name(&"a".repeat(101))); // too long
    }

    #[test]
    fn test_stats() {
        let config = MediaKitConfig::default();
        let client = MediaKitClient::new("http://localhost:8889");
        let allocator = RtspAddressAllocator::new(client, config);

        let stats = allocator.get_stats();
        assert_eq!(stats.allocated_paths, 0);
        assert_eq!(stats.path_prefix, "live");
    }
}
