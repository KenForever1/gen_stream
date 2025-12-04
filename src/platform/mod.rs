use std::path::{Path, PathBuf};
use std::process::Command;
use log::{debug, info, warn};
use serde::{Deserialize, Serialize};

pub mod paths;
pub mod permissions;
pub mod installer;

pub use paths::PlatformPaths;
pub use permissions::PlatformPermissions;
pub use installer::PlatformInstaller;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Platform {
    Windows,
    MacOS,
    Linux,
    Unknown,
}

impl Platform {
    pub fn current() -> Self {
        match std::env::consts::OS {
            "windows" => Platform::Windows,
            "macos" => Platform::MacOS,
            "linux" => Platform::Linux,
            _ => Platform::Unknown,
        }
    }

    pub fn is_windows(&self) -> bool {
        matches!(self, Platform::Windows)
    }

    pub fn is_macos(&self) -> bool {
        matches!(self, Platform::MacOS)
    }

    pub fn_is_linux(&self) -> bool {
        matches!(self, Platform::Linux)
    }

    pub fn is_unix(&self) -> bool {
        self.is_macos() || self.is_linux()
    }

    pub fn executable_extension(&self) -> &'static str {
        match self {
            Platform::Windows => ".exe",
            _ => "",
        }
    }

    pub fn path_separator(&self) -> char {
        match self {
            Platform::Windows => ';',
            _ => ':',
        }
    }

    pub fn get_ffmpeg_command(&self) -> &'static str {
        match self {
            Platform::Windows => "ffmpeg.exe",
            _ => "ffmpeg",
        }
    }

    pub fn get_ffprobe_command(&self) -> &'static str {
        match self {
            Platform::Windows => "ffprobe.exe",
            _ => "ffprobe",
        }
    }

    pub fn get_docker_command(&self) -> &'static str {
        match self {
            Platform::Windows => "docker.exe",
            _ => "docker",
        }
    }

    pub fn get_default_ffmpeg_path(&self) -> PathBuf {
        match self {
            Platform::Windows => {
                // Try to find ffmpeg in common locations
                let paths = vec![
                    PathBuf::from("C:\\Program Files\\FFmpeg\\bin"),
                    PathBuf::from("C:\\Program Files (x86)\\FFmpeg\\bin"),
                    PathBuf::from("C:\\ffmpeg\\bin"),
                ];
                
                for path in paths {
                    let ffmpeg_path = path.join(self.get_ffmpeg_command());
                    if ffmpeg_path.exists() {
                        return path;
                    }
                }
                
                PathBuf::from("ffmpeg")
            }
            Platform::MacOS => {
                // Try common macOS locations
                let paths = vec![
                    PathBuf::from("/usr/local/bin"),
                    PathBuf::from("/opt/homebrew/bin"),
                    PathBuf::from("/opt/local/bin"),
                ];
                
                for path in paths {
                    let ffmpeg_path = path.join(self.get_ffmpeg_command());
                    if ffmpeg_path.exists() {
                        return path;
                    }
                }
                
                PathBuf::from("/usr/local/bin")
            }
            Platform::Linux => {
                // Try common Linux locations
                let paths = vec![
                    PathBuf::from("/usr/bin"),
                    PathBuf::from("/usr/local/bin"),
                    PathBuf::from("/opt/ffmpeg/bin"),
                ];
                
                for path in paths {
                    let ffmpeg_path = path.join(self.get_ffmpeg_command());
                    if ffmpeg_path.exists() {
                        return path;
                    }
                }
                
                PathBuf::from("/usr/bin")
            }
            Platform::Unknown => PathBuf::from(""),
        }
    }

    pub fn get_default_config_dir(&self) -> PathBuf {
        match self {
            Platform::Windows => {
                let app_data = std::env::var("APPDATA")
                    .unwrap_or_else(|_| PathBuf::from("C:\\Users\\Default\\AppData\\Roaming").to_string_lossy().to_string());
                PathBuf::from(app_data).join("rtsp-stream-tool")
            }
            Platform::MacOS => {
                let home = std::env::var("HOME")
                    .unwrap_or_else(|_| "/Users/default".to_string());
                PathBuf::from(home).join("Library").join("Application Support").join("rtsp-stream-tool")
            }
            Platform::Linux => {
                let home = std::env::var("HOME")
                    .unwrap_or_else(|_| "/home/default".to_string());
                PathBuf::from(home).join(".config").join("rtsp-stream-tool")
            }
            Platform::Unknown => PathBuf::from("./config"),
        }
    }

    pub fn get_default_data_dir(&self) -> PathBuf {
        match self {
            Platform::Windows => {
                let program_data = std::env::var("PROGRAMDATA")
                    .unwrap_or_else(|_| "C:\\ProgramData".to_string());
                PathBuf::from(program_data).join("rtsp-stream-tool")
            }
            Platform::MacOS => {
                let home = std::env::var("HOME")
                    .unwrap_or_else(|_| "/Users/default".to_string());
                PathBuf::from(home).join("Library").join("rtsp-stream-tool")
            }
            Platform::Linux => {
                let home = std::env::var("HOME")
                    .unwrap_or_else(|_| "/home/default".to_string());
                PathBuf::from(home).join(".local").join("share").join("rtsp-stream-tool")
            }
            Platform::Unknown => PathBuf::from("./data"),
        }
    }

    pub fn get_default_log_dir(&self) -> PathBuf {
        match self {
            Platform::Windows => {
                let program_data = std::env::var("PROGRAMDATA")
                    .unwrap_or_else(|_| "C:\\ProgramData".to_string());
                PathBuf::from(program_data).join("rtsp-stream-tool").join("logs")
            }
            Platform::MacOS => {
                let home = std::env::var("HOME")
                    .unwrap_or_else(|_| "/Users/default".to_string());
                PathBuf::from(home).join("Library").join("Logs").join("rtsp-stream-tool")
            }
            Platform::Linux => {
                let home = std::env::var("HOME")
                    .unwrap_or_else(|_| "/home/default".to_string());
                PathBuf::from(home).join(".local").join("share").join("rtsp-stream-tool").join("logs")
            }
            Platform::Unknown => PathBuf::from("./logs"),
        }
    }

    pub fn get_temp_dir(&self) -> PathBuf {
        match std::env::temp_dir() {
            path if path.exists() => path,
            _ => match self {
                Platform::Windows => PathBuf::from("C:\\temp"),
                _ => PathBuf::from("/tmp"),
            }
        }
    }

    pub fn check_dependencies(&self) -> PlatformDependencies {
        let mut dependencies = PlatformDependencies::default();

        // Check FFmpeg
        dependencies.ffmpeg_available = self.check_command(self.get_ffmpeg_command());
        
        // Check FFprobe
        dependencies.ffprobe_available = self.check_command(self.get_ffprobe_command());
        
        // Check Docker
        dependencies.docker_available = self.check_command(self.get_docker_command());

        // Check system-specific dependencies
        match self {
            Platform::Windows => {
                dependencies.wsl_available = self.check_command("wsl.exe");
                dependencies.powershell_available = self.check_command("powershell.exe");
            }
            Platform::MacOS => {
                dependencies.brew_available = self.check_command("brew");
                dependencies.launchd_available = self.check_command("launchctl");
            }
            Platform::Linux => {
                dependencies.systemd_available = self.check_command("systemctl");
                dependencies.init_available = self.check_command("service");
            }
            Platform::Unknown => {}
        }

        dependencies
    }

    fn check_command(&self, command: &str) -> bool {
        debug!("Checking command availability: {}", command);
        
        let result = if self.is_windows() {
            Command::new("where")
                .arg(command)
                .output()
        } else {
            Command::new("which")
                .arg(command)
                .output()
        };

        match result {
            Ok(output) => {
                let available = output.status.success();
                if available {
                    debug!("Command found: {}", command);
                } else {
                    debug!("Command not found: {}", command);
                }
                available
            }
            Err(e) => {
                debug!("Failed to check command {}: {}", command, e);
                false
            }
        }
    }

    pub fn get_system_info(&self) -> SystemInfo {
        let mut info = SystemInfo::default();
        info.platform = *self;
        
        // Get OS version
        if let Ok(output) = Command::new("uname").arg("-a").output() {
            info.os_version = String::from_utf8_lossy(&output.stdout).trim().to_string();
        }

        // Get architecture
        info.architecture = std::env::consts::ARCH.to_string();

        // Get CPU info (simplified)
        if let Ok(output) = Command::new("nproc").output() {
            if let Ok(cpu_count) = String::from_utf8_lossy(&output.stdout).trim().parse::<usize>() {
                info.cpu_cores = cpu_count;
            }
        }

        // Get memory info (simplified)
        if self.is_unix() {
            if let Ok(output) = Command::new("free").arg("-h").output() {
                info.memory_info = String::from_utf8_lossy(&output.stdout).trim().to_string();
            }
        }

        info
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlatformDependencies {
    pub ffmpeg_available: bool,
    pub ffprobe_available: bool,
    pub docker_available: bool,
    pub wsl_available: bool,
    pub powershell_available: bool,
    pub brew_available: bool,
    pub launchd_available: bool,
    pub systemd_available: bool,
    pub init_available: bool,
}

impl PlatformDependencies {
    pub fn all_available(&self) -> bool {
        self.ffmpeg_available && 
        self.ffprobe_available && 
        self.docker_available
    }

    pub fn core_available(&self) -> bool {
        self.ffmpeg_available && self.ffprobe_available
    }

    pub fn get_missing(&self) -> Vec<String> {
        let mut missing = Vec::new();
        
        if !self.ffmpeg_available {
            missing.push("FFmpeg".to_string());
        }
        if !self.ffprobe_available {
            missing.push("FFprobe".to_string());
        }
        if !self.docker_available {
            missing.push("Docker".to_string());
        }
        
        missing
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SystemInfo {
    pub platform: Platform,
    pub os_version: String,
    pub architecture: String,
    pub cpu_cores: usize,
    pub memory_info: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_platform_detection() {
        let platform = Platform::current();
        // Test that we can detect the current platform
        assert!(platform != Platform::Unknown);
    }

    #[test]
    fn test_platform_properties() {
        let platform = Platform::current();
        
        // Test platform-specific properties
        let ext = platform.executable_extension();
        let sep = platform.path_separator();
        
        if platform.is_windows() {
            assert_eq!(ext, ".exe");
            assert_eq!(sep, ';');
        } else {
            assert_eq!(ext, "");
            assert_eq!(sep, ':');
        }
    }

    #[test]
    fn test_default_paths() {
        let platform = Platform::current();
        
        let config_dir = platform.get_default_config_dir();
        let data_dir = platform.get_default_data_dir();
        let log_dir = platform.get_default_log_dir();
        
        assert!(!config_dir.as_os_str().is_empty());
        assert!(!data_dir.as_os_str().is_empty());
        assert!(!log_dir.as_os_str().is_empty());
    }

    #[test]
    fn test_dependency_check() {
        let platform = Platform::current();
        let dependencies = platform.check_dependencies();
        
        // At least ffmpeg should be checked
        // We don't assert availability since it depends on the system
        println!("FFmpeg available: {}", dependencies.ffmpeg_available);
        println!("FFprobe available: {}", dependencies.ffprobe_available);
        println!("Docker available: {}", dependencies.docker_available);
    }

    #[test]
    fn test_system_info() {
        let platform = Platform::current();
        let info = platform.get_system_info();
        
        assert_eq!(info.platform, platform);
        assert!(!info.architecture.is_empty());
        
        if info.cpu_cores > 0 {
            println!("CPU cores: {}", info.cpu_cores);
        }
    }
}
