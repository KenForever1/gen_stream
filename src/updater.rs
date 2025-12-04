//! 自动更新模块
//! 
//! 提供应用的自动检查和更新功能

use std::path::Path;
use std::time::{Duration, SystemTime};
use serde::{Deserialize, Serialize};
use tokio::time::sleep;
use crate::error::{AppError, Result};
use crate::models::UpdateInfo;

/// 更新器配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdaterConfig {
    /// 是否启用自动更新
    pub enabled: bool,
    /// 检查更新间隔（小时）
    pub check_interval_hours: u64,
    /// 更新服务器URL
    pub update_server: String,
    /// 当前版本
    pub current_version: String,
    /// 最后检查时间
    pub last_check: Option<SystemTime>,
    /// 自动下载更新
    pub auto_download: bool,
    /// 自动安装更新
    pub auto_install: bool,
    /// 备份当前版本
    pub backup_current: bool,
}

impl Default for UpdaterConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            check_interval_hours: 24,
            update_server: "https://api.github.com/repos/your-org/rtsp-stream-tool".to_string(),
            current_version: env!("CARGO_PKG_VERSION").to_string(),
            last_check: None,
            auto_download: false,
            auto_install: false,
            backup_current: true,
        }
    }
}

/// 更新器
pub struct Updater {
    config: UpdaterConfig,
    client: reqwest::Client,
}

impl Updater {
    /// 创建新的更新器
    pub fn new(config: UpdaterConfig) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("rtsp-stream-tool-updater/1.0")
            .build()
            .expect("Failed to create HTTP client");

        Self { config, client }
    }

    /// 检查更新
    pub async fn check_for_updates(&self) -> Result<Option<UpdateInfo>> {
        if !self.config.enabled {
            return Ok(None);
        }

        // 检查是否需要更新检查
        if let Some(last_check) = self.config.last_check {
            let elapsed = last_check.elapsed().unwrap_or(Duration::MAX);
            let check_interval = Duration::from_secs(self.config.check_interval_hours * 3600);
            
            if elapsed < check_interval {
                return Ok(None);
            }
        }

        // 获取最新发布信息
        let release_info = self.get_latest_release().await?;
        
        // 比较版本
        if self.is_newer_version(&release_info.tag_name, &self.config.current_version) {
            Ok(Some(UpdateInfo {
                version: release_info.tag_name,
                name: release_info.name,
                body: release_info.body.unwrap_or_default(),
                published_at: release_info.published_at,
                download_url: self.get_download_url(&release_info).await?,
                size: release_info.assets
                    .iter()
                    .find(|asset| asset.name.contains("rtsp-stream-tool"))
                    .map(|asset| asset.size)
                    .unwrap_or(0),
            }))
        } else {
            Ok(None)
        }
    }

    /// 下载更新
    pub async fn download_update(&self, update_info: &UpdateInfo) -> Result<String> {
        let response = self.client
            .get(&update_info.download_url)
            .send()
            .await
            .map_err(|e| AppError::NetworkError(e.to_string()))?;

        if !response.status().is_success() {
            return Err(AppError::NetworkError(
                format!("Failed to download update: {}", response.status())
            ));
        }

        let bytes = response
            .bytes()
            .await
            .map_err(|e| AppError::NetworkError(e.to_string()))?;

        // 保存到临时文件
        let temp_dir = std::env::temp_dir();
        let filename = format!("rtsp-stream-tool-update-{}.zip", update_info.version);
        let file_path = temp_dir.join(filename);

        tokio::fs::write(&file_path, bytes)
            .await
            .map_err(|e| AppError::IoError(e.to_string()))?;

        Ok(file_path.to_string_lossy().to_string())
    }

    /// 安装更新
    pub async fn install_update(&self, update_file: &str) -> Result<()> {
        // 备份当前版本
        if self.config.backup_current {
            self.backup_current_version().await?;
        }

        // 解压更新文件
        let temp_dir = std::env::temp_dir();
        let extract_dir = temp_dir.join("rtsp-stream-tool-update");
        
        // 确保目录存在
        tokio::fs::create_dir_all(&extract_dir)
            .await
            .map_err(|e| AppError::IoError(e.to_string()))?;

        // 解压文件
        self.extract_archive(update_file, &extract_dir).await?;

        // 执行安装脚本
        self.run_install_script(&extract_dir).await?;

        // 清理临时文件
        tokio::fs::remove_file(update_file)
            .await
            .map_err(|e| AppError::IoError(e.to_string()))?;

        tokio::fs::remove_dir_all(&extract_dir)
            .await
            .map_err(|e| AppError::IoError(e.to_string()))?;

        Ok(())
    }

    /// 启动自动更新检查
    pub async fn start_auto_update_check(mut self) {
        if !self.config.enabled {
            return;
        }

        loop {
            if let Ok(Some(update_info)) = self.check_for_updates().await {
                log::info!("发现新版本: {}", update_info.version);
                
                // 发送更新通知
                self.notify_update_available(&update_info).await;

                if self.config.auto_download {
                    if let Ok(update_file) = self.download_update(&update_info).await {
                        log::info!("更新下载完成: {}", update_file);
                        
                        if self.config.auto_install {
                            if let Err(e) = self.install_update(&update_file).await {
                                log::error!("更新安装失败: {}", e);
                            } else {
                                log::info!("更新安装完成，应用将重启");
                                // 触发应用重启
                                self.restart_application().await;
                            }
                        }
                    }
                }
            }

            // 等待下次检查
            let interval = Duration::from_secs(self.config.check_interval_hours * 3600);
            sleep(interval).await;
        }
    }

    /// 获取最新发布信息
    async fn get_latest_release(&self) -> Result<GithubRelease> {
        let url = format!("{}/releases/latest", self.config.update_server);
        
        let response = self.client
            .get(&url)
            .header("Accept", "application/vnd.github.v3+json")
            .send()
            .await
            .map_err(|e| AppError::NetworkError(e.to_string()))?;

        if !response.status().is_success() {
            return Err(AppError::NetworkError(
                format!("Failed to get release info: {}", response.status())
            ));
        }

        let release: GithubRelease = response
            .json()
            .await
            .map_err(|e| AppError::NetworkError(e.to_string()))?;

        Ok(release)
    }

    /// 获取下载URL
    async fn get_download_url(&self, release: &GithubRelease) -> Result<String> {
        let platform = get_current_platform();
        let asset_name = format!("rtsp-stream-tool-{}", platform);
        
        for asset in &release.assets {
            if asset.name.contains(&asset_name) {
                return Ok(asset.browser_download_url.clone());
            }
        }

        Err(AppError::UpdateError("No suitable download found".to_string()))
    }

    /// 比较版本号
    fn is_newer_version(&self, latest: &str, current: &str) -> bool {
        let latest_clean = latest.trim_start_matches('v');
        let current_clean = current.trim_start_matches('v');
        
        let latest_parts: Vec<u32> = latest_clean
            .split('.')
            .filter_map(|s| s.parse().ok())
            .collect();
        
        let current_parts: Vec<u32> = current_clean
            .split('.')
            .filter_map(|s| s.parse().ok())
            .collect();

        for i in 0..std::cmp::max(latest_parts.len(), current_parts.len()) {
            let latest = latest_parts.get(i).unwrap_or(&0);
            let current = current_parts.get(i).unwrap_or(&0);
            
            match latest.cmp(current) {
                std::cmp::Ordering::Greater => return true,
                std::cmp::Ordering::Less => return false,
                std::cmp::Ordering::Equal => continue,
            }
        }

        false
    }

    /// 备份当前版本
    async fn backup_current_version(&self) -> Result<()> {
        let current_exe = std::env::current_exe()
            .map_err(|e| AppError::IoError(e.to_string()))?;
        
        let backup_dir = current_exe
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("backup");
        
        tokio::fs::create_dir_all(&backup_dir)
            .await
            .map_err(|e| AppError::IoError(e.to_string()))?;

        let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
        let backup_name = format!("rtsp-stream-tool-backup-{}", timestamp);
        let backup_path = backup_dir.join(backup_name);

        tokio::fs::copy(&current_exe, &backup_path)
            .await
            .map_err(|e| AppError::IoError(e.to_string()))?;

        log::info!("当前版本已备份到: {}", backup_path.display());
        Ok(())
    }

    /// 解压归档文件
    async fn extract_archive(&self, archive_path: &str, extract_dir: &Path) -> Result<()> {
        #[cfg(target_os = "windows")]
        {
            use zip::ZipArchive;
            use std::fs::File;
            
            let file = File::open(archive_path)
                .map_err(|e| AppError::IoError(e.to_string()))?;
            
            let mut archive = ZipArchive::new(file)
                .map_err(|e| AppError::IoError(e.to_string()))?;
            
            archive.extract(extract_dir)
                .map_err(|e| AppError::IoError(e.to_string()))?;
        }
        
        #[cfg(not(target_os = "windows"))]
        {
            use flate2::read::GzDecoder;
            use tar::Archive;
            
            let file = tokio::fs::File::open(archive_path)
                .await
                .map_err(|e| AppError::IoError(e.to_string()))?;
            
            let reader = tokio::io::BufReader::new(file);
            let gz = GzDecoder::new(reader.into_std().await);
            let mut archive = Archive::new(gz);
            
            archive.unpack(extract_dir)
                .map_err(|e| AppError::IoError(e.to_string()))?;
        }

        Ok(())
    }

    /// 运行安装脚本
    async fn run_install_script(&self, extract_dir: &Path) -> Result<()> {
        #[cfg(target_os = "windows")]
        let script_name = "install.bat";
        #[cfg(not(target_os = "windows"))]
        let script_name = "install.sh";

        let script_path = extract_dir.join(script_name);
        
        if script_path.exists() {
            #[cfg(target_os = "windows")]
            {
                let output = tokio::process::Command::new("cmd")
                    .args(&["/C", script_path.to_str().unwrap()])
                    .output()
                    .await
                    .map_err(|e| AppError::ProcessError(e.to_string()))?;

                if !output.status.success() {
                    let error = String::from_utf8_lossy(&output.stderr);
                    return Err(AppError::ProcessError(error.to_string()));
                }
            }
            
            #[cfg(not(target_os = "windows"))]
            {
                let output = tokio::process::Command::new("sh")
                    .arg(script_path)
                    .output()
                    .await
                    .map_err(|e| AppError::ProcessError(e.to_string()))?;

                if !output.status.success() {
                    let error = String::from_utf8_lossy(&output.stderr);
                    return Err(AppError::ProcessError(error.to_string()));
                }
            }
        }

        Ok(())
    }

    /// 发送更新通知
    async fn notify_update_available(&self, update_info: &UpdateInfo) {
        // 这里可以通过WebSocket或其他方式通知前端
        log::info!("更新可用: {} - {}", update_info.version, update_info.name);
    }

    /// 重启应用程序
    async fn restart_application(&self) {
        // 获取当前可执行文件路径
        let current_exe = std::env::current_exe().unwrap();
        
        // 启动新进程
        #[cfg(target_os = "windows")]
        {
            let _ = tokio::process::Command::new("cmd")
                .args(&["/C", "start", "", &current_exe.to_string_lossy()])
                .spawn();
        }
        
        #[cfg(not(target_os = "windows"))]
        {
            let _ = tokio::process::Command::new(&current_exe)
                .spawn();
        }

        // 退出当前进程
        std::process::exit(0);
    }
}

/// 获取当前平台标识
fn get_current_platform() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "x86_64-pc-windows-gnu",
        ("windows", "x86") => "i686-pc-windows-gnu",
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
        ("linux", "aarch64") => "aarch64-unknown-linux-gnu",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        ("macos", "aarch64") => "aarch64-apple-darwin",
        _ => "unknown",
    }
}

/// GitHub 发布信息
#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    name: String,
    body: Option<String>,
    published_at: String,
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    size: u64,
    browser_download_url: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_comparison() {
        let updater = Updater::new(UpdaterConfig::default());
        
        assert!(updater.is_newer_version("v1.2.0", "v1.1.0"));
        assert!(updater.is_newer_version("2.0.0", "1.9.9"));
        assert!(!updater.is_newer_version("1.1.0", "v1.2.0"));
        assert!(!updater.is_newer_version("1.2.0", "v1.2.0"));
    }

    #[test]
    fn test_platform_detection() {
        let platform = get_current_platform();
        assert!(!platform.is_empty());
        assert_ne!(platform, "unknown");
    }
}
