use std::path::{Path, PathBuf};
use log::{debug, warn};
use crate::error::{AppError, Result};
use super::Platform;

pub struct PlatformPaths {
    platform: Platform,
}

impl PlatformPaths {
    pub fn new(platform: Platform) -> Self {
        Self { platform }
    }

    /// Normalize a path for the current platform
    pub fn normalize_path(&self, path: &Path) -> PathBuf {
        let mut normalized = PathBuf::new();

        for component in path.components() {
            let component_str = component.as_os_str().to_string_lossy();
            
            // Handle platform-specific path separators
            let normalized_component = if self.platform.is_windows() {
                // On Windows, convert forward slashes to backslashes
                component_str.replace('/', "\\")
            } else {
                // On Unix-like systems, convert backslashes to forward slashes
                component_str.replace('\\', "/")
            };

            normalized.push(normalized_component);
        }

        // Resolve any relative components
        if let Ok(resolved) = normalized.canonicalize() {
            resolved
        } else {
            normalized
        }
    }

    /// Convert a path to the platform-specific format
    pub fn to_platform_path(&self, path: &str) -> PathBuf {
        let path = path.trim();
        
        if self.platform.is_windows() {
            // Convert forward slashes to backslashes for Windows
            PathBuf::from(path.replace('/', "\\"))
        } else {
            // Convert backslashes to forward slashes for Unix-like systems
            PathBuf::from(path.replace('\\', "/"))
        }
    }

    /// Convert a path to a URL-safe format
    pub fn to_url_path(&self, path: &Path) -> String {
        let path_str = path.to_string_lossy();
        
        // Always use forward slashes for URLs
        let url_path = path_str.replace('\\', "/");
        
        // Ensure path starts with a forward slash if it doesn't have a protocol
        if !url_path.starts_with('/') && !url_path.contains("://") {
            format!("/{}", url_path)
        } else {
            url_path
        }
    }

    /// Get the absolute path, resolving home directory (~) and environment variables
    pub fn expand_path(&self, path: &Path) -> Result<PathBuf> {
        let path_str = path.to_string_lossy();
        let mut expanded = path_str.to_string();

        // Expand ~ to home directory
        if expanded.starts_with('~') {
            let home = self.get_home_dir()?;
            expanded = expanded.replacen('~', &home.to_string_lossy(), 1);
        }

        // Expand environment variables
        if expanded.contains('$') {
            expanded = self.expand_env_vars(&expanded)?;
        }

        // Convert to platform-specific path
        let platform_path = self.to_platform_path(&expanded);
        
        // Resolve to absolute path
        if platform_path.is_absolute() {
            Ok(platform_path)
        } else {
            let current_dir = std::env::current_dir()
                .map_err(|e| AppError::IoError(e))?;
            Ok(current_dir.join(platform_path))
        }
    }

    /// Get the user's home directory
    pub fn get_home_dir(&self) -> Result<PathBuf> {
        match std::env::var("HOME") {
            Ok(home) => Ok(PathBuf::from(home)),
            Err(_) => {
                if self.platform.is_windows() {
                    // Try USERPROFILE on Windows
                    match std::env::var("USERPROFILE") {
                        Ok(home) => Ok(PathBuf::from(home)),
                        Err(_) => {
                            // Fallback to default Windows user directory
                            match std::env::var("USERNAME") {
                                Ok(username) => Ok(PathBuf::from("C:\\Users").join(username)),
                                Err(_) => Err(AppError::ConfigError("Could not determine home directory".to_string())),
                            }
                        }
                    }
                } else {
                    Err(AppError::ConfigError("Could not determine home directory".to_string()))
                }
            }
        }
    }

    /// Get the user's documents directory
    pub fn get_documents_dir(&self) -> Result<PathBuf> {
        if self.platform.is_windows() {
            // Try to get Windows Documents folder
            if let Ok(documents) = std::env::var("USERPROFILE") {
                return Ok(PathBuf::from(documents).join("Documents"));
            }
        }
        
        // Fallback to home directory
        self.get_home_dir().map(|home| home.join("Documents"))
    }

    /// Get the user's downloads directory
    pub fn get_downloads_dir(&self) -> Result<PathBuf> {
        if self.platform.is_windows() {
            // Try to get Windows Downloads folder
            if let Ok(downloads) = std::env::var("USERPROFILE") {
                return Ok(PathBuf::from(downloads).join("Downloads"));
            }
        }
        
        // Fallback to home directory
        self.get_home_dir().map(|home| home.join("Downloads"))
    }

    /// Get the user's desktop directory
    pub fn get_desktop_dir(&self) -> Result<PathBuf> {
        if self.platform.is_windows() {
            // Try to get Windows Desktop folder
            if let Ok(desktop) = std::env::var("USERPROFILE") {
                return Ok(PathBuf::from(desktop).join("Desktop"));
            }
        }
        
        // Fallback to home directory
        self.get_home_dir().map(|home| home.join("Desktop"))
    }

    /// Check if a path exists and is accessible
    pub fn path_exists(&self, path: &Path) -> bool {
        path.exists()
    }

    /// Check if a path is a file
    pub fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    /// Check if a path is a directory
    pub fn is_directory(&self, path: &Path) -> bool {
        path.is_dir()
    }

    /// Create a directory with parents if needed
    pub fn create_dir(&self, path: &Path) -> Result<()> {
        std::fs::create_dir_all(path)
            .map_err(|e| AppError::IoError(e))?;
        debug!("Created directory: {}", path.display());
        Ok(())
    }

    /// Get file size
    pub fn file_size(&self, path: &Path) -> Result<u64> {
        let metadata = std::fs::metadata(path)
            .map_err(|e| AppError::IoError(e))?;
        Ok(metadata.len())
    }

    /// Get file extension
    pub fn file_extension(&self, path: &Path) -> Option<String> {
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(|s| s.to_lowercase())
    }

    /// Check if a file is a video file based on extension
    pub fn is_video_file(&self, path: &Path) -> bool {
        if let Some(ext) = self.file_extension(path) {
            matches!(ext.as_str(), 
                "mp4" | "avi" | "mov" | "mkv" | "wmv" | "flv" | "webm" | "m4v" | 
                "3gp" | "ogv" | "ts" | "mts" | "m2ts"
            )
        } else {
            false
        }
    }

    /// Find files matching a pattern in a directory
    pub fn find_files(&self, dir: &Path, pattern: &str) -> Result<Vec<PathBuf>> {
        if !self.is_directory(dir) {
            return Ok(Vec::new());
        }

        let mut files = Vec::new();
        
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                
                if self.is_file(&path) {
                    let file_name = path.file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("");
                    
                    if self.matches_pattern(file_name, pattern) {
                        files.push(path);
                    }
                }
            }
        }

        Ok(files)
    }

    /// Find video files in a directory
    pub fn find_video_files(&self, dir: &Path) -> Result<Vec<PathBuf>> {
        let mut files = Vec::new();
        
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                
                if self.is_file(&path) && self.is_video_file(&path) {
                    files.push(path);
                }
            }
        }

        Ok(files)
    }

    /// Get a temporary file path
    pub fn get_temp_file(&self, prefix: &str, extension: &str) -> PathBuf {
        let temp_dir = std::env::temp_dir();
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        
        let filename = format!("{}_{}.{}", prefix, timestamp, extension);
        temp_dir.join(filename)
    }

    /// Get a temporary directory path
    pub fn get_temp_dir(&self, prefix: &str) -> PathBuf {
        let temp_dir = std::env::temp_dir();
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        
        let dirname = format!("{}_{}", prefix, timestamp);
        temp_dir.join(dirname)
    }

    /// Validate a path for security and correctness
    pub fn validate_path(&self, path: &Path) -> Result<()> {
        let path_str = path.to_string_lossy();

        // Check for path traversal attempts
        if path_str.contains("..") {
            return Err(AppError::ValidationError("Path contains potentially dangerous parent directory references".to_string()));
        }

        // Check for empty path
        if path_str.is_empty() {
            return Err(AppError::ValidationError("Path cannot be empty".to_string()));
        }

        // Check for invalid characters (platform-specific)
        if self.platform.is_windows() {
            let invalid_chars = ['<', '>', ':', '"', '|', '?', '*'];
            for &ch in &invalid_chars {
                if path_str.contains(ch) {
                    return Err(AppError::ValidationError(format!("Path contains invalid character: {}", ch)));
                }
            }
        } else {
            // Unix-like systems generally don't have filename restrictions except null and slash
            if path_str.contains('\0') {
                return Err(AppError::ValidationError("Path contains null character".to_string()));
            }
        }

        Ok(())
    }

    /// Expand environment variables in a path string
    fn expand_env_vars(&self, path: &str) -> Result<String> {
        let mut expanded = path.to_string();
        
        // Simple environment variable expansion
        while let Some(start) = expanded.find('$') {
            if let Some(end) = expanded[start..].find(|c| c == '/' || c == '\\' || c.is_whitespace()) {
                let var_end = start + end;
                let var_name = &expanded[start + 1..var_end];
                
                if let Ok(value) = std::env::var(var_name) {
                    expanded.replace_range(start..var_end, &value);
                } else {
                    // Remove the variable reference if it doesn't exist
                    expanded.replace_range(start..var_end, "");
                }
            } else {
                // Variable goes to end of string
                let var_name = &expanded[start + 1..];
                
                if let Ok(value) = std::env::var(var_name) {
                    expanded.replace_range(start.., &value);
                } else {
                    // Remove the variable reference if it doesn't exist
                    expanded.replace_range(start.., "");
                }
            }
        }

        Ok(expanded)
    }

    /// Check if a filename matches a pattern (simple glob-like matching)
    fn matches_pattern(&self, filename: &str, pattern: &str) -> bool {
        if pattern == "*" {
            return true;
        }

        if pattern.contains('*') {
            // Simple glob matching
            let pattern_parts: Vec<&str> = pattern.split('*').collect();
            if pattern_parts.len() == 2 {
                let prefix = pattern_parts[0];
                let suffix = pattern_parts[1];
                filename.starts_with(prefix) && filename.ends_with(suffix)
            } else {
                // More complex patterns not supported yet
                filename == pattern
            }
        } else {
            filename == pattern
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_path_normalization() {
        let paths = PlatformPaths::new(Platform::current());
        
        let test_path = Path::new("test/path/file.txt");
        let normalized = paths.normalize_path(test_path);
        
        // Should not be empty
        assert!(!normalized.as_os_str().is_empty());
    }

    #[test]
    fn test_platform_path_conversion() {
        let paths = PlatformPaths::new(Platform::current());
        
        let path_str = "test/path/file.txt";
        let platform_path = paths.to_platform_path(path_str);
        
        assert!(!platform_path.as_os_str().is_empty());
    }

    #[test]
    fn test_url_path_conversion() {
        let paths = PlatformPaths::new(Platform::current());
        
        let test_path = Path::new("test/path/file.txt");
        let url_path = paths.to_url_path(test_path);
        
        assert!(url_path.starts_with('/'));
        assert!(!url_path.contains('\\'));
    }

    #[test]
    fn test_file_extension() {
        let paths = PlatformPaths::new(Platform::current());
        
        let test_path = Path::new("test/video.mp4");
        assert_eq!(paths.file_extension(test_path), Some("mp4".to_string()));
        
        let test_path2 = Path::new("test/video.MP4");
        assert_eq!(paths.file_extension(test_path2), Some("mp4".to_string()));
        
        let test_path3 = Path::new("test/video");
        assert_eq!(paths.file_extension(test_path3), None);
    }

    #[test]
    fn test_video_file_detection() {
        let paths = PlatformPaths::new(Platform::current());
        
        assert!(paths.is_video_file(Path::new("test.mp4")));
        assert!(paths.is_video_file(Path::new("test.avi")));
        assert!(paths.is_video_file(Path::new("test.mov")));
        assert!(!paths.is_video_file(Path::new("test.txt")));
        assert!(!paths.is_video_file(Path::new("test.mp3")));
    }

    #[test]
    fn test_pattern_matching() {
        let paths = PlatformPaths::new(Platform::current());
        
        assert!(paths.matches_pattern("test.txt", "*"));
        assert!(paths.matches_pattern("test.txt", "*.txt"));
        assert!(paths.matches_pattern("test.txt", "test.*"));
        assert!(paths.matches_pattern("test.txt", "test.txt"));
        assert!(!paths.matches_pattern("test.txt", "*.mp4"));
    }

    #[test]
    fn test_temp_file_creation() {
        let paths = PlatformPaths::new(Platform::current());
        
        let temp_file = paths.get_temp_file("test", "txt");
        assert!(temp_file.file_name().unwrap().to_str().unwrap().starts_with("test_"));
        assert!(temp_file.extension().unwrap() == "txt");
    }

    #[test]
    fn test_path_validation() {
        let paths = PlatformPaths::new(Platform::current());
        
        // Valid paths
        assert!(paths.validate_path(Path::new("test.txt")).is_ok());
        assert!(paths.validate_path(Path::new("/home/user/test.txt")).is_ok());
        
        // Invalid paths
        assert!(paths.validate_path(Path::new("")).is_err());
        assert!(paths.validate_path(Path::new("../test.txt")).is_err());
    }

    #[test]
    fn test_find_files() {
        let temp_dir = tempdir().unwrap();
        let paths = PlatformPaths::new(Platform::current());
        
        // Create test files
        std::fs::write(temp_dir.path().join("test1.txt"), "test1").unwrap();
        std::fs::write(temp_dir.path().join("test2.txt"), "test2").unwrap();
        std::fs::write(temp_dir.path().join("video.mp4"), "video").unwrap();
        
        // Find all files
        let all_files = paths.find_files(temp_dir.path(), "*").unwrap();
        assert_eq!(all_files.len(), 3);
        
        // Find txt files
        let txt_files = paths.find_files(temp_dir.path(), "*.txt").unwrap();
        assert_eq!(txt_files.len(), 2);
        
        // Find video files
        let video_files = paths.find_video_files(temp_dir.path()).unwrap();
        assert_eq!(video_files.len(), 1);
    }
}
