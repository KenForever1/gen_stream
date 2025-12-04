use std::process::{Command, Stdio};
use tokio::process::{Command as AsyncCommand, Child as AsyncChild};
use crate::models::{StreamConfig, FFmpegProgress};
use crate::error::{AppError, Result};
use log::{debug, info, warn, error};

pub struct FFmpegCommandBuilder {
    binary_path: String,
    config: StreamConfig,
}

impl FFmpegCommandBuilder {
    pub fn new(binary_path: &str, config: StreamConfig) -> Self {
        Self {
            binary_path: binary_path.to_string(),
            config,
        }
    }

    pub fn build_command(&self) -> Result<Vec<String>> {
        let mut cmd = vec![self.binary_path.clone()];

        // Input options
        cmd.push("-re".to_string()); // Read input at native frame rate
        
        // Handle loop option - some FFmpeg versions don't support -stream_loop -1
        if let Some(loop_count) = self.config.loop_count {
            if loop_count != -1 {
                cmd.push("-stream_loop".to_string());
                cmd.push(loop_count.to_string());
            }
        }

        // Input file
        cmd.push("-i".to_string());
        cmd.push(self.config.video_path.clone());

        // Video codec options
        let codec = self.config.codec.as_deref().unwrap_or("copy");
        cmd.push("-c:v".to_string());
        cmd.push(codec.to_string());

        // Audio codec options
        cmd.push("-c:a".to_string());
        cmd.push("copy".to_string());

        // // Bitrate
        // if let Some(bitrate) = self.config.bitrate {
        //     cmd.push("-b:v".to_string());
        //     cmd.push(format!("{}k", bitrate / 1000));
        // }

        // // Resolution
        // if let Some(resolution) = &self.config.resolution {
        //     cmd.push("-s".to_string());
        //     cmd.push(resolution.clone());
        // }

        // Format options for RTSP
        cmd.push("-f".to_string());
        cmd.push("rtsp".to_string());

        // RTSP transport options
        cmd.push("-rtsp_transport".to_string());
        cmd.push("tcp".to_string());

        // Output URL
        cmd.push(self.config.rtsp_url.clone());

        debug!("Built FFmpeg command: {:?}", cmd);
        Ok(cmd)
    }

    pub fn build_sync_command(&self) -> Result<Command> {
        let args = self.build_command()?;
        let mut cmd = Command::new(&args[0]);
        cmd.args(&args[1..]);
        
        // Redirect stderr to stdout for capturing progress
        cmd.stderr(Stdio::piped());
        cmd.stdout(Stdio::piped());
        
        Ok(cmd)
    }

    pub async fn build_async_command(&self) -> Result<AsyncChild> {
        let args = self.build_command()?;
        let mut cmd = AsyncCommand::new(&args[0]);
        cmd.args(&args[1..]);
        
        // Redirect stderr to stdout for capturing progress
        cmd.stderr(Stdio::piped());
        cmd.stdout(Stdio::piped());
        
        // Kill the process when the child is dropped
        cmd.kill_on_drop(true);
        
        let child = cmd.spawn()
            .map_err(|e| AppError::ProcessError(format!("Failed to start FFmpeg: {}", e)))?;
        
        Ok(child)
    }
}

pub struct FFmpegProcess {
    child: AsyncChild,
    stream_id: String,
}

impl FFmpegProcess {
    pub fn new(child: AsyncChild, stream_id: String) -> Self {
        Self { child, stream_id }
    }

    pub fn id(&self) -> &str {
        &self.stream_id
    }

    pub async fn wait(mut self) -> Result<std::process::ExitStatus> {
        let status = self.child.wait()
            .await
            .map_err(|e| AppError::ProcessError(format!("Failed to wait for FFmpeg process: {}", e)))?;
        Ok(status)
    }

    pub async fn try_wait(&mut self) -> Result<Option<std::process::ExitStatus>> {
        let status = self.child.try_wait()
            .map_err(|e| AppError::ProcessError(format!("Failed to check FFmpeg process status: {}", e)))?;
        Ok(status)
    }

    pub fn start_kill(&mut self) -> Result<()> {
        self.child.start_kill()
            .map_err(|e| AppError::ProcessError(format!("Failed to kill FFmpeg process: {}", e)))?;
        Ok(())
    }
}

pub struct FFmpegOutputParser;

impl FFmpegOutputParser {
    pub fn parse_progress(line: &str) -> Option<FFmpegProgress> {
        // FFmpeg progress output format:
        // frame=1234 fps=25.0 q=28.0 size=1234567kB time=00:01:23.45 bitrate=1024.0kbits/s speed=1.0x
        
        let line = line.trim();
        if !line.starts_with("frame=") {
            return None;
        }

        let mut progress = FFmpegProgress {
            frame: 0,
            fps: 0.0,
            bitrate: 0,
            total_size: 0,
            out_time: 0.0,
            speed: 0.0,
            progress: 0.0,
        };

        for part in line.split_whitespace() {
            if let Some(value) = part.strip_prefix("frame=") {
                progress.frame = value.parse().unwrap_or(0);
            } else if let Some(value) = part.strip_prefix("fps=") {
                progress.fps = value.parse().unwrap_or(0.0);
            } else if let Some(value) = part.strip_prefix("bitrate=") {
                let bitrate_str = value.trim_end_matches("kbits/s");
                progress.bitrate = (bitrate_str.parse::<f32>().unwrap_or(0.0) * 1000.0) as u32;
            } else if let Some(value) = part.strip_prefix("size=") {
                let size_str = value.trim_end_matches("kB");
                progress.total_size = (size_str.parse::<f64>().unwrap_or(0.0) * 1024.0) as u64;
            } else if let Some(value) = part.strip_prefix("time=") {
                progress.out_time = Self::parse_time(value);
            } else if let Some(value) = part.strip_prefix("speed=") {
                let speed_str = value.trim_end_matches("x");
                progress.speed = speed_str.parse().unwrap_or(0.0);
            }
        }

        Some(progress)
    }

    fn parse_time(time_str: &str) -> f64 {
        // Parse time in format HH:MM:SS.ms
        let parts: Vec<&str> = time_str.split(':').collect();
        if parts.len() != 3 {
            return 0.0;
        }

        let hours: f64 = parts[0].parse().unwrap_or(0.0);
        let minutes: f64 = parts[1].parse().unwrap_or(0.0);
        let seconds: f64 = parts[2].parse().unwrap_or(0.0);

        hours * 3600.0 + minutes * 60.0 + seconds
    }

    pub fn parse_duration(line: &str) -> Option<f64> {
        // Look for duration in format: Duration: 00:01:23.45, start: 0.000000
        if let Some(duration_part) = line.split("Duration: ").nth(1) {
            if let Some(duration_str) = duration_part.split(',').next() {
                return Some(Self::parse_time(duration_str.trim()));
            }
        }
        None
    }

    pub fn is_error_line(line: &str) -> bool {
        line.to_lowercase().contains("error") || 
        line.to_lowercase().contains("failed") ||
        line.to_lowercase().contains("invalid")
    }

    pub fn extract_error_message(line: &str) -> String {
        line.trim().to_string()
    }
}

pub struct FFmpegLoopManager {
    binary_path: String,
    config: StreamConfig,
}

impl FFmpegLoopManager {
    pub fn new(binary_path: &str, config: StreamConfig) -> Self {
        Self {
            binary_path: binary_path.to_string(),
            config,
        }
    }

    pub async fn run_with_loop<F>(&self, mut _on_progress: F) -> Result<()>
    where   F: FnMut(FFmpegProgress) + Send + 'static,
    {
        let mut loop_count = 0;
        
        loop {
            info!("Starting FFmpeg iteration {} for stream: {}", loop_count + 1, self.config.id);
            
            let builder = FFmpegCommandBuilder::new(&self.binary_path, self.config.clone());
            let mut child = builder.build_async_command().await?;

            // Monitor the process
            let mut exited = false;
            
            while !exited {
                tokio::select! {
                    // Sleep for a bit before checking process status
                    _ = tokio::time::sleep(tokio::time::Duration::from_millis(100)) => {
                        // Check if process has exited
                        match child.try_wait() {
                            Ok(Some(status)) => {
                                if !status.success() {
                                    warn!("FFmpeg process exited with status: {}", status);
                                } else {
                                    info!("FFmpeg process completed successfully");
                                }
                                exited = true;
                            }
                            Ok(None) => {
                                // Process still running, continue monitoring
                            }
                            Err(e) => {
                                error!("Error checking FFmpeg process: {}", e);
                                exited = true;
                            }
                        }
                    }
                    
                    // Handle graceful shutdown on task cancellation
                    _ = tokio::signal::ctrl_c() => {
                        info!("Received interrupt signal, stopping FFmpeg");
                        let _ = child.start_kill();
                        return Ok(());
                    }
                }
            }

            // Check if we should continue looping
            match self.config.loop_count {
                Some(-1) => {
                    info!("Restarting FFmpeg for infinite loop");
                    loop_count += 1;
                    tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
                }
                Some(0) => {
                    info!("Loop count is 0, stopping");
                    break;
                }
                Some(count) => {
                    loop_count += 1;
                    if loop_count >= count {
                        info!("Completed {} loop iterations, stopping", count);
                        break;
                    }
                    info!("Restarting FFmpeg for loop {}/{}", loop_count + 1, count);
                    tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
                }
                None => {
                    info!("No loop specified, stopping");
                    break;
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::StreamConfig;

    #[test]
    fn test_ffmpeg_command_builder() {
        let config = StreamConfig::new(
            "test".to_string(),
            "/path/to/video.mp4".to_string(),
            "rtsp://localhost:554/live/test".to_string(),
        );

        let builder = FFmpegCommandBuilder::new("ffmpeg", config);
        let cmd = builder.build_command().unwrap();

        assert!(cmd.contains(&"ffmpeg".to_string()));
        assert!(cmd.contains(&"-re".to_string()));
        assert!(cmd.contains(&"-i".to_string()));
        assert!(cmd.contains(&"/path/to/video.mp4".to_string()));
        assert!(cmd.contains(&"-f".to_string()));
        assert!(cmd.contains(&"rtsp".to_string()));
        assert!(cmd.contains(&"rtsp://localhost:554/live/test".to_string()));
    }

    #[test]
    fn test_parse_progress() {
        let line = "frame=1234 fps=25.0 q=28.0 size=1234567kB time=00:01:23.45 bitrate=1024.0kbits/s speed=1.0x";
        let progress = FFmpegOutputParser::parse_progress(line).unwrap();

        assert_eq!(progress.frame, 1234);
        assert_eq!(progress.fps, 25.0);
        assert_eq!(progress.bitrate, 1024000);
        assert_eq!(progress.speed, 1.0);
    }

    #[test]
    fn test_parse_time() {
        assert_eq!(FFmpegOutputParser::parse_time("00:01:23.45"), 83.45);
        assert_eq!(FFmpegOutputParser::parse_time("01:23:45.67"), 5025.67);
        assert_eq!(FFmpegOutputParser::parse_time("invalid"), 0.0);
    }
}
