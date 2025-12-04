use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{RwLock, mpsc, oneshot};
use tokio::process::{Child as AsyncChild, Command as AsyncCommand};
use tokio::time::{interval, Duration};
use log::{info, warn, error};
use crate::state::{StreamStatusUpdate};
use crate::state::AppState;
use crate::stream::ffmpeg::{FFmpegCommandBuilder, FFmpegLoopManager};
use crate::error::{AppError, Result};

pub struct StreamManager {
    pub state: Arc<AppState>,
    pub ffmpeg_binary: String,
    pub processes: Arc<RwLock<HashMap<String, StreamProcess>>>,
    loop_tasks: Arc<RwLock<HashMap<String, tokio::task::JoinHandle<()>>>>,
    loop_shutdown_senders: Arc<RwLock<HashMap<String, oneshot::Sender<()>>>>,
    status_rx: mpsc::UnboundedReceiver<StreamStatusUpdate>,
}

pub struct StreamProcess {
    child: AsyncChild,
    stream_id: String,
}

// #[derive(Debug)]
// struct StreamStatusUpdate {
//     stream_id: String,
//     status: StreamStatus,
// }

impl StreamManager {
    pub fn new(state: Arc<AppState>, ffmpeg_binary: String, status_rx: mpsc::UnboundedReceiver<StreamStatusUpdate>) -> Self {
        Self {
            state,
            ffmpeg_binary,
            processes: Arc::new(RwLock::new(HashMap::new())),
            loop_tasks: Arc::new(RwLock::new(HashMap::new())),
            loop_shutdown_senders: Arc::new(RwLock::new(HashMap::new())),
            status_rx,
        }
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting StreamManager");
        
        // Start status update handler
        let state = self.state.clone();
        let mut status_rx = std::mem::replace(&mut self.status_rx, tokio::sync::mpsc::unbounded_channel().1);
        tokio::spawn(async move {
            while let Some(update) = status_rx.recv().await {
                if let Err(e) = state.update_stream_status(&update.stream_id, update.status).await {
                    error!("Failed to update stream status: {}", e);
                }
            }
        });

        // Start system status monitor
        let state_clone = self.state.clone();
        tokio::spawn(async move {
            let mut interval = interval(Duration::from_secs(5));
            loop {
                interval.tick().await;
                if let Err(e) = Self::update_system_status(&state_clone).await {
                    error!("Failed to update system status: {}", e);
                }
            }
        });

        // Start process monitor
        let processes = self.processes.clone();
        let state_clone = self.state.clone();
        tokio::spawn(async move {
            let mut interval = interval(Duration::from_secs(1));
            loop {
                interval.tick().await;
                if let Err(e) = Self::monitor_processes(&processes, &state_clone).await {
                    error!("Failed to monitor processes: {}", e);
                }
            }
        });

        Ok(())
    }

    pub async fn start_stream(&self, stream_id: &str) -> Result<()> {
        info!("Starting stream: {}", stream_id);

        // Get stream configuration
        let config = self.state.get_stream(stream_id).await
            .ok_or_else(|| AppError::NotFound(format!("Stream {} not found", stream_id)))?;

        if !config.enabled {
            return Err(AppError::StreamError(format!("Stream {} is disabled", stream_id)));
        }

        // Check if stream is already running
        let processes = self.processes.read().await;
        if processes.contains_key(stream_id) {
            return Err(AppError::StreamError(format!("Stream {} is already running", stream_id)));
        }
        drop(processes);

        // Validate video file exists
        if !tokio::fs::metadata(&config.video_path).await.is_ok() {
            return Err(AppError::StreamError(format!("Video file not found: {}", config.video_path)));
        }

        // Update stream status to starting
        self.state.start_stream(stream_id).await?;

        let stream_id_clone = stream_id.to_string();
        let ffmpeg_binary = self.ffmpeg_binary.clone();
        let config_clone = config.clone();
        let state_clone = self.state.clone();

        // Start FFmpeg process with loop support
        if config.loop_count.unwrap_or(0) != 0 {
            // Use FFmpegLoopManager for streams with loop enabled
            let manager = FFmpegLoopManager::new(&ffmpeg_binary, config_clone);
            
            // Create a cancellation token for this loop task
            let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();
            
            // Spawn the loop manager in a separate task
            let state_for_error = state_clone.clone();
            let stream_id_for_error = stream_id_clone.clone();
            let stream_id_for_task = stream_id.to_string();
            
            let loop_task = tokio::spawn(async move {
                let manager_result = {
                    let state_for_progress = state_for_error.clone();
                    let stream_id = stream_id_for_error.clone();
                    
                    tokio::select! {
                        result = manager.run_with_loop(move |progress| {
                            let state = state_for_progress.clone();
                            let stream_id = stream_id.clone();
                            
                            tokio::spawn(async move {
                                if let Err(e) = state.update_stream_progress(
                                    &stream_id,
                                    progress.fps,
                                    progress.bitrate,
                                    progress.frame,
                                    progress.out_time,
                                    progress.speed,
                                ).await {
                                    error!("Failed to update stream progress: {}", e);
                                }
                            });
                        }) => {
                            result
                        }
                        _ = shutdown_rx => {
                            info!("Loop task for stream {} received shutdown signal", stream_id_for_task);
                            Ok(())
                        }
                    }
                };
                
                if let Err(e) = manager_result {
                    error!("FFmpeg loop manager error for stream {}: {}", stream_id_for_error, e);
                    let _ = state_for_error.set_stream_error(&stream_id_for_error, format!("FFmpeg error: {}", e)).await;
                }
            });

            // Store the loop task handle and shutdown sender
            let mut loop_tasks = self.loop_tasks.write().await;
            loop_tasks.insert(stream_id.to_string(), loop_task);
            drop(loop_tasks);
            
            let mut shutdown_senders = self.loop_shutdown_senders.write().await;
            shutdown_senders.insert(stream_id.to_string(), shutdown_tx);
            drop(shutdown_senders);

            // Store placeholder process for tracking - use a process that won't exit
            let dummy_child = AsyncCommand::new("tail")
                .arg("-f")
                .arg("/dev/null")  // This will run indefinitely
                .spawn()
                .map_err(|e| AppError::ProcessError(format!("Failed to create dummy process: {}", e)))?;
            
            let process = StreamProcess {
                child: dummy_child,
                stream_id: stream_id.to_string(),  // Use original stream ID
            };

            let mut processes = self.processes.write().await;
            processes.insert(stream_id.to_string(), process);
            drop(processes);
        } else {
            // Standard FFmpeg process without loop
            let builder = FFmpegCommandBuilder::new(&self.ffmpeg_binary, config.clone());
            let child = builder.build_async_command().await?;
            
            let stream_id = stream_id.to_string();
            let process = StreamProcess {
                child,
                stream_id: stream_id.clone(),
            };

            // Store process
            let mut processes = self.processes.write().await;
            processes.insert(stream_id.clone(), process);
            drop(processes);

            // Start output monitoring
            self.start_output_monitor(stream_id.clone()).await?;
        }

        info!("Stream {} started successfully", stream_id);
        Ok(())
    }

    pub async fn stop_stream(&self, stream_id: &str) -> Result<()> {
        info!("Stopping stream: {}", stream_id);

        // First, send shutdown signal to loop task if it exists
        let mut shutdown_senders = self.loop_shutdown_senders.write().await;
        if let Some(shutdown_tx) = shutdown_senders.remove(stream_id) {
            info!("Sending shutdown signal to loop task for stream: {}", stream_id);
            // Send the shutdown signal (ignore error if receiver is already dropped)
            let _ = shutdown_tx.send(());
        }
        drop(shutdown_senders);

        // Then abort the loop task if it still exists
        let mut loop_tasks = self.loop_tasks.write().await;
        if let Some(task) = loop_tasks.remove(stream_id) {
            info!("Aborting loop task for stream: {}", stream_id);
            task.abort();
        }
        drop(loop_tasks);

        // Remove process
        let mut processes = self.processes.write().await;
        if let Some(mut process) = processes.remove(stream_id) {
            // For loop processes, we can't directly kill the FFmpegLoopManager task
            // The task will detect the process removal and exit gracefully
            // For regular processes, kill the child process
            // Try to kill the process, but don't worry if it fails (e.g., for loop manager tasks)
            if let Err(e) = process.child.start_kill() {
                info!("Process kill attempt for stream {}: {}", stream_id, e);
            }
        }
        drop(processes);

        // Update stream status
        self.state.stop_stream(stream_id).await?;

        info!("Stream {} stopped successfully", stream_id);
        Ok(())
    }

    pub async fn restart_stream(&self, stream_id: &str) -> Result<()> {
        info!("Restarting stream: {}", stream_id);

        // Stop if running
        {
            let processes = self.processes.read().await;
            if processes.contains_key(stream_id) {
                drop(processes);
                self.stop_stream(stream_id).await?;
            }
        }

        // Start again
        self.start_stream(stream_id).await?;

        info!("Stream {} restarted successfully", stream_id);
        Ok(())
    }

    async fn start_output_monitor(&self, stream_id: String) -> Result<()> {
        // This is a simplified version - in a real implementation, you would
        // capture and parse FFmpeg output to get progress information
        let state = self.state.clone();
        tokio::spawn(async move {
            // Simulate progress updates
            let mut interval = interval(Duration::from_millis(500));
            let mut frame_count = 0;
            
            loop {
                interval.tick().await;
                
                // Check if stream is still running
                let status = state.get_stream_status(&stream_id).await;
                if let Some(stream_status) = status {
                    if !stream_status.is_running {
                        break;
                    }
                } else {
                    break;
                }

                // Simulate progress update - only for non-loop streams
                // Loop streams will get their progress updates from FFmpegLoopManager
                if let Some(config) = state.get_stream(&stream_id).await {
                    if config.loop_count.unwrap_or(0) == 0 {
                        frame_count += 15; // Assuming 30fps, updating every 500ms
                        let _ = state.update_stream_progress(
                            &stream_id,
                            30.0, // fps
                            2000000, // bitrate
                            frame_count,
                            frame_count as f64 / 30.0, // time in seconds
                            1.0, // speed
                        ).await;
                    }
                } else {
                    break;
                }
            }
        });

        Ok(())
    }

    pub async fn monitor_processes(
        processes: &Arc<RwLock<HashMap<String, StreamProcess>>>,
        state: &AppState,
    ) -> Result<()> {
        use futures::future::join_all;
        
        let mut processes_to_update = Vec::new();
        
        {
            let processes_guard = processes.read().await;
            let mut stream_status_tasks = Vec::new();
            
            for (stream_id, _) in processes_guard.iter() {
                // For each running stream, check if it's still valid
                let state_clone = state.clone();
                let stream_id_clone = stream_id.clone();
                
                let task = async move {
                    match state_clone.get_stream(&stream_id_clone).await {
                        Some(config) => {
                            // For loop streams, we maintain running state regardless of process status
                            // For regular streams, check if they should be kept running
                            if config.loop_count.unwrap_or(0) != 0 {
                                // Loop streams should stay running
                                Ok(None)
                            } else {
                                // Regular streams need process monitoring
                                Ok(Some(stream_id_clone))
                            }
                        }
                        None => {
                            // Stream configuration not found, should be removed
                            Err(stream_id_clone)
                        }
                    }
                };
                stream_status_tasks.push(task);
            }
            
            // Wait for all status checks to complete
            let results = join_all(stream_status_tasks).await;
            
            for result in results {
                match result {
                    Ok(Some(stream_id)) => {
                        // Regular stream that needs process monitoring
                        processes_to_update.push(stream_id);
                    }
                    Ok(None) => {
                        // Loop stream - no action needed, keep it running
                    }
                    Err(stream_id) => {
                        // Stream configuration missing, mark for removal
                        warn!("Stream configuration for {} not found, marking for removal", stream_id);
                        processes_to_update.push(stream_id);
                    }
                }
            }
        }
        
        // Now monitor only the streams that need monitoring
        if !processes_to_update.is_empty() {
            let mut processes_guard = processes.write().await;
            let mut processes_to_remove = Vec::new();
            
            for stream_id in processes_to_update {
                if let Some(process) = processes_guard.get_mut(&stream_id) {
                    match process.child.try_wait() {
                        Ok(Some(status)) => {
                            if !status.success() {
                                warn!("FFmpeg process for stream {} exited with status: {}", stream_id, status);
                                let _ = state.set_stream_error(&stream_id, format!("FFmpeg process exited with status: {}", status)).await;
                            } else {
                                info!("FFmpeg process for stream {} completed successfully", stream_id);
                                let _ = state.stop_stream(&stream_id).await;
                            }
                            processes_to_remove.push(stream_id);
                        }
                        Ok(None) => {
                            // Process still running
                        }
                        Err(e) => {
                            error!("Error checking process for stream {}: {}", stream_id, e);
                            let _ = state.set_stream_error(&stream_id, format!("Process error: {}", e)).await;
                            processes_to_remove.push(stream_id);
                        }
                    }
                }
            }
            
            // Remove dead processes
            for stream_id in processes_to_remove {
                processes_guard.remove(&stream_id);
            }
        }

        Ok(())
    }

    pub async fn update_system_status(state: &AppState) -> Result<()> {
        use sysinfo::{System, SystemExt, CpuExt};

        let mut system = System::new_all();
        system.refresh_all();

        let cpu_usage = system.global_cpu_info().cpu_usage();
        let total_memory = system.total_memory();
        let used_memory = system.used_memory();

        let active_streams = state.get_active_streams_count().await;
        let total_streams = state.get_total_streams_count().await;

        state.update_system_status(|status| {
            status.cpu_usage = cpu_usage;
            status.memory_usage = used_memory;
            status.total_memory = total_memory;
            status.active_streams = active_streams;
            status.total_streams = total_streams;
            status.last_update = chrono::Utc::now();
        }).await;

        Ok(())
    }

    pub async fn get_stream_logs(&self, _stream_id: &str) -> Result<Vec<String>> {
        // In a real implementation, you would store and retrieve logs
        // For now, return empty vector
        Ok(Vec::new())
    }

    pub async fn get_running_streams(&self) -> Vec<String> {
        let processes = self.processes.read().await;
        processes.keys().cloned().collect()
    }

    pub async fn is_stream_running(&self, stream_id: &str) -> bool {
        let processes = self.processes.read().await;
        processes.contains_key(stream_id)
    }

    pub async fn cleanup(&self) -> Result<()> {
        info!("Cleaning up StreamManager");

        // Get all running streams first
        let running_streams = self.get_running_streams().await;
        
        // Stop all running streams
        for stream_id in running_streams {
            if let Err(e) = self.stop_stream(&stream_id).await {
                error!("Failed to stop stream {}: {}", stream_id, e);
            }
        }

        // Also clean up any remaining loop tasks and shutdown senders
        {
            let mut loop_tasks = self.loop_tasks.write().await;
            for (stream_id, task) in loop_tasks.drain() {
                info!("Aborting remaining loop task for stream: {}", stream_id);
                task.abort();
            }
        }

        {
            let mut shutdown_senders = self.loop_shutdown_senders.write().await;
            shutdown_senders.clear();
        }

        // Clear all processes
        {
            let mut processes = self.processes.write().await;
            processes.clear();
        }

        info!("StreamManager cleanup completed");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppState;
    use crate::models::StreamConfig;

    #[tokio::test]
    async fn test_stream_manager() {
        let (state, _rx) = AppState::new();
        let (_, status_rx) = tokio::sync::mpsc::unbounded_channel();
        let manager = StreamManager::new(
            Arc::new(state),
            "ffmpeg".to_string(),
            status_rx,
        );

        // Test initial state
        let running = manager.get_running_streams().await;
        assert_eq!(running.len(), 0);
    }
}
