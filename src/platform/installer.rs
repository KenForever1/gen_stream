use std::path::{Path, PathBuf};
use std::process::Command;
use log::{debug, info, warn, error};
use crate::error::{AppError, Result};
use super::{Platform, PlatformDependencies};

pub struct PlatformInstaller {
    platform: Platform,
}

#[derive(Debug, Clone)]
pub struct InstallConfig {
    pub install_dir: PathBuf,
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub log_dir: PathBuf,
    pub create_desktop_shortcut: bool,
    pub create_start_menu_entry: bool,
    pub add_to_path: bool,
    pub install_dependencies: bool,
    pub auto_start: bool,
}

impl Default for InstallConfig {
    fn default() -> Self {
        let platform = Platform::current();
        Self {
            install_dir: platform.get_default_data_dir(),
            config_dir: platform.get_default_config_dir(),
            data_dir: platform.get_default_data_dir(),
            log_dir: platform.get_default_log_dir(),
            create_desktop_shortcut: true,
            create_start_menu_entry: true,
            add_to_path: false,
            install_dependencies: true,
            auto_start: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct InstallStatus {
    pub success: bool,
    pub installed_files: Vec<PathBuf>,
    pub created_directories: Vec<PathBuf>,
    pub installed_dependencies: Vec<String>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

impl PlatformInstaller {
    pub fn new(platform: Platform) -> Self {
        Self { platform }
    }

    /// Install the application with the given configuration
    pub async fn install(&self, config: &InstallConfig) -> Result<InstallStatus> {
        info!("Starting installation for platform: {:?}", self.platform);
        
        let mut status = InstallStatus {
            success: false,
            installed_files: Vec::new(),
            created_directories: Vec::new(),
            installed_dependencies: Vec::new(),
            errors: Vec::new(),
            warnings: Vec::new(),
        };

        // Step 1: Create directories
        if let Err(e) = self.create_directories(config, &mut status).await {
            status.errors.push(format!("Failed to create directories: {}", e));
            return Ok(status);
        }

        // Step 2: Install dependencies if requested
        if config.install_dependencies {
            if let Err(e) = self.install_dependencies(&mut status).await {
                status.errors.push(format!("Failed to install dependencies: {}", e));
                return Ok(status);
            }
        }

        // Step 3: Install application files
        if let Err(e) = self.install_application_files(config, &mut status).await {
            status.errors.push(format!("Failed to install application files: {}", e));
            return Ok(status);
        }

        // Step 4: Create shortcuts and menu entries
        if let Err(e) = self.create_shortcuts(config, &mut status).await {
            status.warnings.push(format!("Failed to create shortcuts: {}", e));
        }

        // Step 5: Configure auto-start if requested
        if config.auto_start {
            if let Err(e) = self.configure_auto_start(config, &mut status).await {
                status.warnings.push(format!("Failed to configure auto-start: {}", e));
            }
        }

        status.success = status.errors.is_empty();
        info!("Installation completed. Success: {}", status.success);
        
        Ok(status)
    }

    /// Uninstall the application
    pub async fn uninstall(&self, config: &InstallConfig) -> Result<InstallStatus> {
        info!("Starting uninstallation for platform: {:?}", self.platform);
        
        let mut status = InstallStatus {
            success: false,
            installed_files: Vec::new(),
            created_directories: Vec::new(),
            installed_dependencies: Vec::new(),
            errors: Vec::new(),
            warnings: Vec::new(),
        };

        // Step 1: Remove auto-start configuration
        if let Err(e) = self.remove_auto_start(config, &mut status).await {
            status.warnings.push(format!("Failed to remove auto-start: {}", e));
        }

        // Step 2: Remove shortcuts and menu entries
        if let Err(e) = self.remove_shortcuts(config, &mut status).await {
            status.warnings.push(format!("Failed to remove shortcuts: {}", e));
        }

        // Step 3: Remove application files
        if let Err(e) = self.remove_application_files(config, &mut status).await {
            status.errors.push(format!("Failed to remove application files: {}", e));
        }

        // Step 4: Remove directories (if empty)
        if let Err(e) = self.remove_directories(config, &mut status).await {
            status.warnings.push(format!("Failed to remove directories: {}", e));
        }

        status.success = status.errors.is_empty();
        info!("Uninstallation completed. Success: {}", status.success);
        
        Ok(status)
    }

    /// Create necessary directories
    async fn create_directories(&self, config: &InstallConfig, status: &mut InstallStatus) -> Result<()> {
        debug!("Creating directories...");

        let directories = vec![
            &config.install_dir,
            &config.config_dir,
            &config.data_dir,
            &config.log_dir,
        ];

        for dir in &directories {
            if !dir.exists() {
                std::fs::create_dir_all(dir)
                    .map_err(|e| AppError::IoError(e))?;
                status.created_directories.push(dir.clone());
                debug!("Created directory: {}", dir.display());
            }
        }

        Ok(())
    }

    /// Install platform-specific dependencies
    async fn install_dependencies(&self, status: &mut InstallStatus) -> Result<()> {
        debug!("Installing dependencies...");

        match self.platform {
            Platform::Windows => {
                self.install_windows_dependencies(status).await?;
            }
            Platform::MacOS => {
                self.install_macos_dependencies(status).await?;
            }
            Platform::Linux => {
                self.install_linux_dependencies(status).await?;
            }
            Platform::Unknown => {
                status.warnings.push("Unknown platform, skipping dependency installation".to_string());
            }
        }

        Ok(())
    }

    /// Install Windows dependencies
    async fn install_windows_dependencies(&self, status: &mut InstallStatus) -> Result<()> {
        // Install FFmpeg using Chocolatey if available
        if Command::new("choco").output().is_ok() {
            info!("Installing FFmpeg using Chocolatey...");
            match Command::new("choco")
                .args(&["install", "ffmpeg", "-y"])
                .output()
            {
                Ok(output) if output.status.success() => {
                    status.installed_dependencies.push("FFmpeg (Chocolatey)".to_string());
                    info!("FFmpeg installed successfully via Chocolatey");
                }
                _ => {
                    status.warnings.push("Failed to install FFmpeg via Chocolatey".to_string());
                }
            }
        }

        // Install Docker Desktop if not available
        if !Command::new("docker").output().is_ok() {
            status.warnings.push("Docker not found. Please install Docker Desktop manually".to_string());
        }

        Ok(())
    }

    /// Install macOS dependencies
    async fn install_macos_dependencies(&self, status: &mut InstallStatus) -> Result<()> {
        // Install FFmpeg using Homebrew if available
        if Command::new("brew").output().is_ok() {
            info!("Installing FFmpeg using Homebrew...");
            match Command::new("brew")
                .args(&["install", "ffmpeg"])
                .output()
            {
                Ok(output) if output.status.success() => {
                    status.installed_dependencies.push("FFmpeg (Homebrew)".to_string());
                    info!("FFmpeg installed successfully via Homebrew");
                }
                _ => {
                    status.warnings.push("Failed to install FFmpeg via Homebrew".to_string());
                }
            }
        } else {
            status.warnings.push("Homebrew not found. Please install Homebrew first".to_string());
        }

        // Install Docker Desktop if not available
        if !Command::new("docker").output().is_ok() {
            status.warnings.push("Docker not found. Please install Docker Desktop manually".to_string());
        }

        Ok(())
    }

    /// Install Linux dependencies
    async fn install_linux_dependencies(&self, status: &mut InstallStatus) -> Result<()> {
        // Try different package managers
        let package_managers = vec![
            ("apt", vec!["install", "-y", "ffmpeg"]),
            ("yum", vec!["install", "-y", "ffmpeg"]),
            ("dnf", vec!["install", "-y", "ffmpeg"]),
            ("pacman", vec!["-S", "--noconfirm", "ffmpeg"]),
        ];

        for (pm, args) in package_managers {
            if Command::new(pm).output().is_ok() {
                info!("Installing FFmpeg using {}...", pm);
                match Command::new(pm).args(&args).output() {
                    Ok(output) if output.status.success() => {
                        status.installed_dependencies.push(format!("FFmpeg ({})", pm));
                        info!("FFmpeg installed successfully via {}", pm);
                        break;
                    }
                    _ => {
                        debug!("Failed to install FFmpeg via {}", pm);
                    }
                }
            }
        }

        // Install Docker if not available
        if !Command::new("docker").output().is_ok() {
            status.warnings.push("Docker not found. Please install Docker manually".to_string());
        }

        Ok(())
    }

    /// Install application files
    async fn install_application_files(&self, config: &InstallConfig, status: &mut InstallStatus) -> Result<()> {
        debug!("Installing application files...");

        // This is a placeholder - in a real implementation, you would
        // copy the actual application files to the install directory
        
        // For now, we'll just create some placeholder files
        let config_file = config.config_dir.join("config.toml");
        std::fs::write(&config_file, "# RTSP Stream Tool Configuration\n")?;
        status.installed_files.push(config_file);

        let log_file = config.log_dir.join("app.log");
        std::fs::write(&log_file, "")?;
        status.installed_files.push(log_file);

        debug!("Application files installed");
        Ok(())
    }

    /// Create desktop shortcuts and menu entries
    async fn create_shortcuts(&self, config: &InstallConfig, status: &mut InstallStatus) -> Result<()> {
        debug!("Creating shortcuts...");

        match self.platform {
            Platform::Windows => {
                self.create_windows_shortcuts(config, status).await?;
            }
            Platform::MacOS => {
                self.create_macos_shortcuts(config, status).await?;
            }
            Platform::Linux => {
                self.create_linux_shortcuts(config, status).await?;
            }
            Platform::Unknown => {
                status.warnings.push("Unknown platform, skipping shortcut creation".to_string());
            }
        }

        Ok(())
    }

    /// Create Windows shortcuts
    async fn create_windows_shortcuts(&self, config: &InstallConfig, status: &mut InstallStatus) -> Result<()> {
        if config.create_desktop_shortcut {
            // This would require creating a .lnk file, which is complex
            // For now, just add a warning
            status.warnings.push("Windows shortcut creation not implemented".to_string());
        }

        if config.create_start_menu_entry {
            status.warnings.push("Start menu entry creation not implemented".to_string());
        }

        Ok(())
    }

    /// Create macOS shortcuts
    async fn create_macos_shortcuts(&self, config: &InstallConfig, status: &mut InstallStatus) -> Result<()> {
        if config.create_desktop_shortcut {
            // Create alias on desktop
            let desktop_dir = dirs::desktop_dir().unwrap_or_else(|| PathBuf::from("~/Desktop"));
            let alias_path = desktop_dir.join("RTSP Stream Tool");
            
            // This would require using macOS-specific APIs to create an alias
            status.warnings.push("macOS alias creation not implemented".to_string());
        }

        Ok(())
    }

    /// Create Linux shortcuts
    async fn create_linux_shortcuts(&self, config: &InstallConfig, status: &mut InstallStatus) -> Result<()> {
        if config.create_desktop_shortcut {
            // Create .desktop file
            let desktop_dir = dirs::desktop_dir().unwrap_or_else(|| PathBuf::from("~/Desktop"));
            let desktop_file = desktop_dir.join("rtsp-stream-tool.desktop");
            
            let desktop_entry = format!(
                "[Desktop Entry]\n\
                Name=RTSP Stream Tool\n\
                Comment=RTSP Video Streaming Tool\n\
                Exec={}\n\
                Icon={}\n\
                Terminal=false\n\
                Type=Application\n\
                Categories=AudioVideo;Video;\n",
                config.install_dir.join("rtsp-stream-tool").display(),
                config.install_dir.join("icon.png").display()
            );

            if let Err(e) = std::fs::write(&desktop_file, desktop_entry) {
                status.warnings.push(format!("Failed to create desktop file: {}", e));
            } else {
                status.installed_files.push(desktop_file);
            }
        }

        Ok(())
    }

    /// Configure auto-start
    async fn configure_auto_start(&self, config: &InstallConfig, status: &mut InstallStatus) -> Result<()> {
        debug!("Configuring auto-start...");

        match self.platform {
            Platform::Windows => {
                self.configure_windows_auto_start(config, status).await?;
            }
            Platform::MacOS => {
                self.configure_macos_auto_start(config, status).await?;
            }
            Platform::Linux => {
                self.configure_linux_auto_start(config, status).await?;
            }
            Platform::Unknown => {
                status.warnings.push("Unknown platform, skipping auto-start configuration".to_string());
            }
        }

        Ok(())
    }

    /// Configure Windows auto-start using registry
    async fn configure_windows_auto_start(&self, config: &InstallConfig, status: &mut InstallStatus) -> Result<()> {
        // This would require Windows registry access
        status.warnings.push("Windows auto-start configuration not implemented".to_string());
        Ok(())
    }

    /// Configure macOS auto-start using launchd
    async fn configure_macos_auto_start(&self, config: &InstallConfig, status: &mut InstallStatus) -> Result<()> {
        let launch_agent_dir = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("~"))
            .join("Library/LaunchAgents");

        if !launch_agent_dir.exists() {
            std::fs::create_dir_all(&launch_agent_dir)?;
        }

        let plist_file = launch_agent_dir.join("com.rtspstream.tool.plist");
        let plist_content = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>com.rtspstream.tool</string>
    <key>ProgramArguments</key>
    <array>
        <string>{}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <true/>
</dict>
</plist>"#,
            config.install_dir.join("rtsp-stream-tool").display()
        );

        if let Err(e) = std::fs::write(&plist_file, plist_content) {
            status.warnings.push(format!("Failed to create launch agent: {}", e));
        } else {
            status.installed_files.push(plist_file);
        }

        Ok(())
    }

    /// Configure Linux auto-start using systemd
    async fn configure_linux_auto_start(&self, config: &InstallConfig, status: &mut InstallStatus) -> Result<()> {
        let service_file = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("~"))
            .join(".config/systemd/user/rtsp-stream-tool.service");

        if let Some(parent) = service_file.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let service_content = format!(
            r#"[Unit]
Description=RTSP Stream Tool
After=network.target

[Service]
Type=simple
ExecStart={}
Restart=always
RestartSec=5
User={}

[Install]
WantedBy=default.target"#,
            config.install_dir.join("rtsp-stream-tool").display(),
            std::env::var("USER").unwrap_or_else(|_| "user".to_string())
        );

        if let Err(e) = std::fs::write(&service_file, service_content) {
            status.warnings.push(format!("Failed to create systemd service: {}", e));
        } else {
            status.installed_files.push(service_file);
            
            // Enable the service
            if let Err(_) = Command::new("systemctl")
                .args(&["--user", "enable", "rtsp-stream-tool.service"])
                .output()
            {
                status.warnings.push("Failed to enable systemd service".to_string());
            }
        }

        Ok(())
    }

    /// Remove auto-start configuration
    async fn remove_auto_start(&self, config: &InstallConfig, status: &mut InstallStatus) -> Result<()> {
        debug!("Removing auto-start configuration...");

        match self.platform {
            Platform::MacOS => {
                let launch_agent_file = dirs::home_dir()
                    .unwrap_or_else(|| PathBuf::from("~"))
                    .join("Library/LaunchAgents/com.rtspstream.tool.plist");
                
                if launch_agent_file.exists() {
                    if let Err(e) = std::fs::remove_file(&launch_agent_file) {
                        status.warnings.push(format!("Failed to remove launch agent: {}", e));
                    }
                }
            }
            Platform::Linux => {
                let service_file = dirs::home_dir()
                    .unwrap_or_else(|| PathBuf::from("~"))
                    .join(".config/systemd/user/rtsp-stream-tool.service");
                
                if service_file.exists() {
                    if let Err(e) = std::fs::remove_file(&service_file) {
                        status.warnings.push(format!("Failed to remove systemd service: {}", e));
                    }
                }
            }
            _ => {
                status.warnings.push("Auto-start removal not implemented for this platform".to_string());
            }
        }

        Ok(())
    }

    /// Remove shortcuts
    async fn remove_shortcuts(&self, config: &InstallConfig, status: &mut InstallStatus) -> Result<()> {
        debug!("Removing shortcuts...");

        match self.platform {
            Platform::Linux => {
                let desktop_file = dirs::desktop_dir()
                    .unwrap_or_else(|| PathBuf::from("~/Desktop"))
                    .join("rtsp-stream-tool.desktop");
                
                if desktop_file.exists() {
                    if let Err(e) = std::fs::remove_file(&desktop_file) {
                        status.warnings.push(format!("Failed to remove desktop file: {}", e));
                    }
                }
            }
            _ => {
                status.warnings.push("Shortcut removal not implemented for this platform".to_string());
            }
        }

        Ok(())
    }

    /// Remove application files
    async fn remove_application_files(&self, config: &InstallConfig, status: &mut InstallStatus) -> Result<()> {
        debug!("Removing application files...");

        // Remove config files
        let config_file = config.config_dir.join("config.toml");
        if config_file.exists() {
            if let Err(e) = std::fs::remove_file(&config_file) {
                status.warnings.push(format!("Failed to remove config file: {}", e));
            }
        }

        Ok(())
    }

    /// Remove directories (if empty)
    async fn remove_directories(&self, config: &InstallConfig, status: &mut InstallStatus) -> Result<()> {
        debug!("Removing directories...");

        let directories = vec![
            &config.log_dir,
            &config.config_dir,
            &config.data_dir,
        ];

        for dir in &directories {
            if dir.exists() {
                match std::fs::read_dir(dir) {
                    Ok(mut entries) => {
                        if entries.next().is_none() {
                            // Directory is empty, remove it
                            if let Err(e) = std::fs::remove_dir(dir) {
                                status.warnings.push(format!("Failed to remove directory {}: {}", dir.display(), e));
                            }
                        }
                    }
                    Err(e) => {
                        status.warnings.push(format!("Failed to read directory {}: {}", dir.display(), e));
                    }
                }
            }
        }

        Ok(())
    }

    /// Check if the application is installed
    pub fn is_installed(&self, config: &InstallConfig) -> bool {
        config.install_dir.exists() && 
        config.config_dir.exists() && 
        config.config_dir.join("config.toml").exists()
    }

    /// Get installation requirements
    pub fn get_install_requirements(&self) -> Vec<String> {
        let mut requirements = Vec::new();

        match self.platform {
            Platform::Windows => {
                requirements.push("Windows 10 or later".to_string());
                requirements.push("Administrator privileges (recommended)".to_string());
                requirements.push("Docker Desktop (optional)".to_string());
            }
            Platform::MacOS => {
                requirements.push("macOS 10.14 or later".to_string());
                requirements.push("Homebrew (recommended)".to_string());
                requirements.push("Docker Desktop (optional)".to_string());
            }
            Platform::Linux => {
                requirements.push("Linux with systemd or init".to_string());
                requirements.push("Package manager (apt, yum, dnf, or pacman)".to_string());
                requirements.push("Docker (optional)".to_string());
            }
            Platform::Unknown => {
                requirements.push("Unknown platform requirements".to_string());
            }
        }

        requirements
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_install_config_default() {
        let config = InstallConfig::default();
        assert!(!config.install_dir.as_os_str().is_empty());
        assert!(!config.config_dir.as_os_str().is_empty());
        assert!(config.create_desktop_shortcut);
        assert!(config.install_dependencies);
    }

    #[test]
    fn test_installer_creation() {
        let installer = PlatformInstaller::new(Platform::current());
        // Test that installer is created successfully
    }

    #[test]
    fn test_install_requirements() {
        let installer = PlatformInstaller::new(Platform::current());
        let requirements = installer.get_install_requirements();
        assert!(!requirements.is_empty());
    }

    #[test]
    fn test_installation_check() {
        let installer = PlatformInstaller::new(Platform::current());
        let config = InstallConfig::default();
        
        // This will likely return false since we haven't actually installed anything
        let is_installed = installer.is_installed(&config);
        println!("Is installed: {}", is_installed);
    }
}
