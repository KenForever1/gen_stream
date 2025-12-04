use std::path::{Path, PathBuf};
use std::process::Command;
use log::{debug, warn, info};
use crate::error::{AppError, Result};
use super::Platform;

pub struct PlatformPermissions {
    platform: Platform,
}

#[derive(Debug, Clone, Default)]
pub struct PermissionStatus {
    pub can_read_files: bool,
    pub can_write_files: bool,
    pub can_execute_files: bool,
    pub can_create_directories: bool,
    pub can_delete_files: bool,
    pub can_access_network: bool,
    pub can_bind_ports: bool,
    pub can_access_system_resources: bool,
    pub is_admin: bool,
    pub issues: Vec<String>,
}

impl PermissionStatus {
    pub fn all_permissions_ok(&self) -> bool {
        self.can_read_files &&
        self.can_write_files &&
        self.can_execute_files &&
        self.can_create_directories &&
        self.can_delete_files &&
        self.can_access_network &&
        self.can_bind_ports
    }

    pub fn has_critical_issues(&self) -> bool {
        !self.can_read_files || 
        !self.can_write_files || 
        !self.can_execute_files ||
        !self.can_create_directories
    }
}

impl PlatformPermissions {
    pub fn new(platform: Platform) -> Self {
        Self { platform }
    }

    /// Check all permissions for the current platform
    pub async fn check_all_permissions(&self) -> Result<PermissionStatus> {
        let mut status = PermissionStatus::default();
        
        debug!("Checking platform permissions for {:?}", self.platform);

        // Check basic file permissions
        status.can_read_files = self.check_read_permission().await;
        status.can_write_files = self.check_write_permission().await;
        status.can_execute_files = self.check_execute_permission().await;
        status.can_create_directories = self.check_directory_creation_permission().await;
        status.can_delete_files = self.check_delete_permission().await;

        // Check network permissions
        status.can_access_network = self.check_network_permission().await;
        status.can_bind_ports = self.check_port_binding_permission().await;

        // Check system resource access
        status.can_access_system_resources = self.check_system_resource_permission().await;

        // Check admin/root privileges
        status.is_admin = self.check_admin_privileges().await;

        // Collect issues
        self.collect_permission_issues(&mut status);

        info!("Permission check completed. Admin: {}, All OK: {}", 
              status.is_admin, status.all_permissions_ok());

        Ok(status)
    }

    /// Check read permission
    async fn check_read_permission(&self) -> bool {
        let test_file = self.get_test_file_path();
        
        match std::fs::File::open(&test_file) {
            Ok(_) => {
                debug!("Read permission: OK");
                true
            }
            Err(e) => {
                debug!("Read permission failed: {}", e);
                false
            }
        }
    }

    /// Check write permission
    async fn check_write_permission(&self) -> bool {
        let test_file = self.get_test_file_path();
        
        match std::fs::write(&test_file, "test") {
            Ok(_) => {
                debug!("Write permission: OK");
                // Clean up
                let _ = std::fs::remove_file(&test_file);
                true
            }
            Err(e) => {
                debug!("Write permission failed: {}", e);
                false
            }
        }
    }

    /// Check execute permission
    async fn check_execute_permission(&self) -> bool {
        let test_file = self.get_test_file_path();
        
        // Create a simple test script
        let script_content = if self.platform.is_windows() {
            "@echo off\necho test".to_string()
        } else {
            "#!/bin/sh\necho test".to_string()
        };

        if let Err(e) = std::fs::write(&test_file, script_content) {
            debug!("Failed to create test script: {}", e);
            return false;
        }

        // Try to execute it
        let result = if self.platform.is_windows() {
            Command::new("cmd")
                .args(&["/C", &test_file.to_string_lossy()])
                .output()
        } else {
            Command::new("sh")
                .arg(&test_file)
                .output()
        };

        // Clean up
        let _ = std::fs::remove_file(&test_file);

        match result {
            Ok(output) => {
                let success = output.status.success();
                debug!("Execute permission: {}", if success { "OK" } else { "FAILED" });
                success
            }
            Err(e) => {
                debug!("Execute permission failed: {}", e);
                false
            }
        }
    }

    /// Check directory creation permission
    async fn check_directory_creation_permission(&self) -> bool {
        let test_dir = self.get_test_dir_path();
        
        match std::fs::create_dir(&test_dir) {
            Ok(_) => {
                debug!("Directory creation permission: OK");
                // Clean up
                let _ = std::fs::remove_dir(&test_dir);
                true
            }
            Err(e) => {
                debug!("Directory creation permission failed: {}", e);
                false
            }
        }
    }

    /// Check delete permission
    async fn check_delete_permission(&self) -> bool {
        let test_file = self.get_test_file_path();
        
        // Create a file first
        if std::fs::write(&test_file, "test").is_err() {
            return false;
        }

        // Try to delete it
        match std::fs::remove_file(&test_file) {
            Ok(_) => {
                debug!("Delete permission: OK");
                true
            }
            Err(e) => {
                debug!("Delete permission failed: {}", e);
                false
            }
        }
    }

    /// Check network access permission
    async fn check_network_permission(&self) -> bool {
        // Try to connect to a common host
        let hosts = vec![
            "8.8.8.8:53",  // Google DNS
            "1.1.1.1:53",  // Cloudflare DNS
        ];

        for host in hosts {
            match tokio::net::TcpStream::connect(host).await {
                Ok(_) => {
                    debug!("Network permission: OK (connected to {})", host);
                    return true;
                }
                Err(e) => {
                    debug!("Network test failed for {}: {}", host, e);
                }
            }
        }

        debug!("Network permission: FAILED");
        false
    }

    /// Check port binding permission
    async fn check_port_binding_permission(&self) -> bool {
        // Try to bind to a high port (should be allowed)
        let test_port = 34567;
        
        match tokio::net::TcpListener::bind(format!("0.0.0.0:{}", test_port)).await {
            Ok(_) => {
                debug!("Port binding permission: OK (port {})", test_port);
                true
            }
            Err(e) => {
                debug!("Port binding permission failed: {}", e);
                false
            }
        }
    }

    /// Check system resource access permission
    async fn check_system_resource_permission(&self) -> bool {
        match self.platform {
            Platform::Windows => {
                // Try to access Windows system info
                match Command::new("systeminfo").output() {
                    Ok(_) => {
                        debug!("System resource access: OK");
                        true
                    }
                    Err(e) => {
                        debug!("System resource access failed: {}", e);
                        false
                    }
                }
            }
            Platform::MacOS | Platform::Linux => {
                // Try to read /proc/cpuinfo on Linux or sysctl on macOS
                let cmd = if self.platform.is_macos() { "sysctl" } else { "cat" };
                let arg = if self.platform.is_macos() { "hw.ncpu" } else { "/proc/cpuinfo" };
                
                match Command::new(cmd).arg(arg).output() {
                    Ok(_) => {
                        debug!("System resource access: OK");
                        true
                    }
                    Err(e) => {
                        debug!("System resource access failed: {}", e);
                        false
                    }
                }
            }
            Platform::Unknown => false,
        }
    }

    /// Check admin/root privileges
    async fn check_admin_privileges(&self) -> bool {
        match self.platform {
            Platform::Windows => {
                // On Windows, try to run a command that requires admin
                match Command::new("net").args(&["session"]).output() {
                    Ok(output) => {
                        let is_admin = output.status.success();
                        debug!("Admin privileges: {}", if is_admin { "YES" } else { "NO" });
                        is_admin
                    }
                    Err(_) => {
                        debug!("Admin privileges: NO (failed to check)");
                        false
                    }
                }
            }
            Platform::MacOS | Platform::Linux => {
                // On Unix-like systems, check if we're root
                match std::env::var("USER") {
                    Ok(user) => {
                        let is_root = user == "root";
                        debug!("Admin privileges: {} (user: {})", 
                               if is_root { "YES" } else { "NO" }, user);
                        is_root
                    }
                    Err(_) => {
                        debug!("Admin privileges: NO (no USER env var)");
                        false
                    }
                }
            }
            Platform::Unknown => false,
        }
    }

    /// Check if we can access a specific directory
    pub fn can_access_directory(&self, path: &Path) -> bool {
        if !path.exists() {
            return false;
        }

        // Try to read the directory
        match std::fs::read_dir(path) {
            Ok(_) => true,
            Err(_) => false,
        }
    }

    /// Check if we can write to a specific directory
    pub fn can_write_to_directory(&self, path: &Path) -> bool {
        if !path.exists() {
            return false;
        }

        let test_file = path.join(".rtsp_stream_tool_write_test");
        
        match std::fs::write(&test_file, "test") {
            Ok(_) => {
                // Clean up
                let _ = std::fs::remove_file(&test_file);
                true
            }
            Err(_) => false,
        }
    }

    /// Request elevated privileges (platform-specific)
    pub async fn request_elevated_privileges(&self) -> Result<bool> {
        info!("Requesting elevated privileges...");

        match self.platform {
            Platform::Windows => {
                // On Windows, we could use UAC to restart with elevated privileges
                // This is complex and would require a separate executable
                warn!("Elevated privilege request not implemented for Windows");
                Ok(false)
            }
            Platform::MacOS => {
                // On macOS, we could use osascript to request admin access
                match Command::new("osascript")
                    .arg("-e")
                    .arg("do shell script \"echo test\" with administrator privileges")
                    .output()
                {
                    Ok(output) => Ok(output.status.success()),
                    Err(e) => {
                        warn!("Failed to request elevated privileges on macOS: {}", e);
                        Ok(false)
                    }
                }
            }
            Platform::Linux => {
                // On Linux, we can use pkexec or sudo
                match Command::new("pkexec")
                    .arg("echo")
                    .arg("test")
                    .output()
                {
                    Ok(output) => Ok(output.status.success()),
                    Err(_) => {
                        // Try sudo as fallback
                        match Command::new("sudo")
                            .arg("-n")
                            .arg("echo")
                            .arg("test")
                            .output()
                        {
                            Ok(output) => Ok(output.status.success()),
                            Err(e) => {
                                warn!("Failed to request elevated privileges on Linux: {}", e);
                                Ok(false)
                            }
                        }
                    }
                }
            }
            Platform::Unknown => Ok(false),
        }
    }

    /// Get test file path for permission checking
    fn get_test_file_path(&self) -> PathBuf {
        let temp_dir = std::env::temp_dir();
        temp_dir.join(".rtsp_stream_tool_test_file")
    }

    /// Get test directory path for permission checking
    fn get_test_dir_path(&self) -> PathBuf {
        let temp_dir = std::env::temp_dir();
        temp_dir.join(".rtsp_stream_tool_test_dir")
    }

    /// Collect permission issues for reporting
    fn collect_permission_issues(&self, status: &mut PermissionStatus) {
        if !status.can_read_files {
            status.issues.push("Cannot read files".to_string());
        }
        if !status.can_write_files {
            status.issues.push("Cannot write files".to_string());
        }
        if !status.can_execute_files {
            status.issues.push("Cannot execute files".to_string());
        }
        if !status.can_create_directories {
            status.issues.push("Cannot create directories".to_string());
        }
        if !status.can_delete_files {
            status.issues.push("Cannot delete files".to_string());
        }
        if !status.can_access_network {
            status.issues.push("Cannot access network".to_string());
        }
        if !status.can_bind_ports {
            status.issues.push("Cannot bind to ports".to_string());
        }
        if !status.can_access_system_resources {
            status.issues.push("Cannot access system resources".to_string());
        }
    }

    /// Get recommended actions for permission issues
    pub fn get_permission_recommendations(&self, status: &PermissionStatus) -> Vec<String> {
        let mut recommendations = Vec::new();

        if status.has_critical_issues() {
            recommendations.push("Consider running the application with elevated privileges".to_string());
        }

        if !status.can_write_files {
            recommendations.push("Check directory write permissions".to_string());
        }

        if !status.can_bind_ports {
            recommendations.push("Check if ports are available or try running with admin privileges".to_string());
        }

        if !status.can_access_network {
            recommendations.push("Check firewall and network settings".to_string());
        }

        if self.platform.is_windows() && !status.is_admin {
            recommendations.push("On Windows, right-click and 'Run as administrator'".to_string());
        }

        if (self.platform.is_macos() || self.platform.is_linux()) && !status.is_admin {
            recommendations.push("On Unix-like systems, try using 'sudo' to run the application".to_string());
        }

        recommendations
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_permission_check() {
        let permissions = PlatformPermissions::new(Platform::current());
        let status = permissions.check_all_permissions().await.unwrap();
        
        // We can't assert specific values since they depend on the system
        println!("Permission status: {:?}", status);
        println!("All permissions OK: {}", status.all_permissions_ok());
        println!("Has critical issues: {}", status.has_critical_issues());
    }

    #[test]
    fn test_directory_access_check() {
        let permissions = PlatformPermissions::new(Platform::current());
        
        // Test with temp directory
        let temp_dir = tempdir().unwrap();
        assert!(permissions.can_access_directory(temp_dir.path()));
        assert!(permissions.can_write_to_directory(temp_dir.path()));
        
        // Test with non-existent directory
        let non_existent = PathBuf::from("/non/existent/path");
        assert!(!permissions.can_access_directory(&non_existent));
        assert!(!permissions.can_write_to_directory(&non_existent));
    }

    #[test]
    fn test_permission_recommendations() {
        let permissions = PlatformPermissions::new(Platform::current());
        
        let mut status = PermissionStatus::default();
        status.can_write_files = false;
        status.can_bind_ports = false;
        
        let recommendations = permissions.get_permission_recommendations(&status);
        assert!(!recommendations.is_empty());
        assert!(recommendations.iter().any(|r| r.contains("write")));
        assert!(recommendations.iter().any(|r| r.contains("port")));
    }
}
