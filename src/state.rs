use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{RwLock, mpsc};
use crate::models::{StreamConfig, StreamStatus, SystemStatus, MediaKitStatus};
use crate::error::Result;

#[derive(Clone)]
pub struct AppState {
    pub streams: Arc<RwLock<HashMap<String, StreamConfig>>>,
    pub stream_status: Arc<RwLock<HashMap<String, StreamStatus>>>,
    pub system_status: Arc<RwLock<SystemStatus>>,
    pub status_broadcast: mpsc::UnboundedSender<StreamStatusUpdate>,
}

pub struct StreamStatusUpdate {
    pub stream_id: String,
    pub status: StreamStatus,
}

impl AppState {
    pub fn new() -> (Self, mpsc::UnboundedReceiver<StreamStatusUpdate>) {
        let (tx, rx) = mpsc::unbounded_channel();
        
        let state = Self {
            streams: Arc::new(RwLock::new(HashMap::new())),
            stream_status: Arc::new(RwLock::new(HashMap::new())),
            system_status: Arc::new(RwLock::new(SystemStatus::new())),
            status_broadcast: tx,
        };

        (state, rx)
    }

    pub async fn add_stream(&self, stream: StreamConfig) -> Result<()> {
        let mut streams = self.streams.write().await;
        let mut status = self.stream_status.write().await;
        
        streams.insert(stream.id.clone(), stream.clone());
        status.insert(stream.id.clone(), StreamStatus::new(stream.id.clone()));
        
        // Send status update
        if let Some(stream_status) = status.get(&stream.id) {
            let _ = self.status_broadcast.send(StreamStatusUpdate {
                stream_id: stream.id.clone(),
                status: stream_status.clone(),
            });
        }
        
        Ok(())
    }

    pub async fn remove_stream(&self, stream_id: &str) -> Result<Option<StreamConfig>> {
        let mut streams = self.streams.write().await;
        let mut status = self.stream_status.write().await;
        
        let stream = streams.remove(stream_id);
        status.remove(stream_id);
        
        Ok(stream)
    }

    pub async fn update_stream(&self, stream: StreamConfig) -> Result<bool> {
        let mut streams = self.streams.write().await;
        
        if streams.contains_key(&stream.id) {
            streams.insert(stream.id.clone(), stream);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub async fn get_stream(&self, stream_id: &str) -> Option<StreamConfig> {
        let streams = self.streams.read().await;
        streams.get(stream_id).cloned()
    }

    pub async fn get_all_streams(&self) -> Vec<StreamConfig> {
        let streams = self.streams.read().await;
        streams.values().cloned().collect()
    }

    pub async fn get_stream_status(&self, stream_id: &str) -> Option<StreamStatus> {
        let status = self.stream_status.read().await;
        status.get(stream_id).cloned()
    }

    pub async fn update_stream_status(&self, stream_id: &str, new_status: StreamStatus) -> Result<()> {
        let mut status = self.stream_status.write().await;
        status.insert(stream_id.to_string(), new_status.clone());
        
        // Send status update
        let _ = self.status_broadcast.send(StreamStatusUpdate {
            stream_id: stream_id.to_string(),
            status: new_status,
        });
        
        Ok(())
    }

    pub async fn start_stream(&self, stream_id: &str) -> Result<()> {
        let mut status = self.stream_status.write().await;
        if let Some(stream_status) = status.get_mut(stream_id) {
            stream_status.start();
            
            // Send status update
            let _ = self.status_broadcast.send(StreamStatusUpdate {
                stream_id: stream_id.to_string(),
                status: stream_status.clone(),
            });
        }
        Ok(())
    }

    pub async fn stop_stream(&self, stream_id: &str) -> Result<()> {
        let mut status = self.stream_status.write().await;
        if let Some(stream_status) = status.get_mut(stream_id) {
            stream_status.stop();
            
            // Send status update
            let _ = self.status_broadcast.send(StreamStatusUpdate {
                stream_id: stream_id.to_string(),
                status: stream_status.clone(),
            });
        }
        Ok(())
    }

    pub async fn set_stream_error(&self, stream_id: &str, error: String) -> Result<()> {
        let mut status = self.stream_status.write().await;
        if let Some(stream_status) = status.get_mut(stream_id) {
            stream_status.set_error(error.clone());
            
            // Send status update
            let _ = self.status_broadcast.send(StreamStatusUpdate {
                stream_id: stream_id.to_string(),
                status: stream_status.clone(),
            });
        }
        Ok(())
    }

    pub async fn get_all_stream_status(&self) -> HashMap<String, StreamStatus> {
        let status = self.stream_status.read().await;
        status.clone()
    }

    pub async fn update_system_status<F>(&self, updater: F) -> Result<()>
    where
        F: FnOnce(&mut SystemStatus),
    {
        let mut system_status = self.system_status.write().await;
        updater(&mut system_status);
        Ok(())
    }

    pub async fn get_system_status(&self) -> SystemStatus {
        let system_status = self.system_status.read().await;
        system_status.clone()
    }

    pub async fn get_active_streams_count(&self) -> usize {
        let status = self.stream_status.read().await;
        status.values().filter(|s| s.is_running).count()
    }

    pub async fn get_total_streams_count(&self) -> usize {
        let streams = self.streams.read().await;
        streams.len()
    }

    pub async fn update_stream_progress(&self, stream_id: &str, fps: f32, bitrate: u32, frames: u64, time: f64, speed: f32) -> Result<()> {
        let mut status = self.stream_status.write().await;
        if let Some(stream_status) = status.get_mut(stream_id) {
            stream_status.update(fps, bitrate, frames, time, speed);
            
            // Send status update
            let _ = self.status_broadcast.send(StreamStatusUpdate {
                stream_id: stream_id.to_string(),
                status: stream_status.clone(),
            });
        }
        Ok(())
    }

    pub async fn set_mediakit_status(&self, status: MediaKitStatus) -> Result<()> {
        let mut system_status = self.system_status.write().await;
        system_status.mediakit_status = status;
        Ok(())
    }

    pub async fn load_from_config(&self, streams: Vec<StreamConfig>) -> Result<()> {
        let mut streams_map = self.streams.write().await;
        let mut status_map = self.stream_status.write().await;
        
        for stream in streams {
            let stream_id = stream.id.clone();
            streams_map.insert(stream_id.clone(), stream);
            status_map.insert(stream_id.clone(), StreamStatus::new(stream_id));
        }
        
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::StreamConfig;

    #[tokio::test]
    async fn test_stream_management() {
        let (state, _rx) = AppState::new();
        
        // Test adding a stream
        let stream = StreamConfig::new(
            "test".to_string(),
            "/path/to/video.mp4".to_string(),
            "rtsp://localhost:554/live/test".to_string(),
        );
        
        state.add_stream(stream.clone()).await.unwrap();
        
        // Test getting the stream
        let retrieved = state.get_stream(&stream.id).await.unwrap();
        assert_eq!(retrieved.id, stream.id);
        
        // Test getting all streams
        let all_streams = state.get_all_streams().await;
        assert_eq!(all_streams.len(), 1);
        assert_eq!(all_streams[0].id, stream.id);
        
        // Test removing the stream
        let removed = state.remove_stream(&stream.id).await.unwrap();
        assert!(removed.is_some());
        assert_eq!(removed.unwrap().id, stream.id);
        
        // Verify it's gone
        let all_streams = state.get_all_streams().await;
        assert_eq!(all_streams.len(), 0);
    }

    #[tokio::test]
    async fn test_stream_status() {
        let (state, _rx) = AppState::new();
        
        let stream = StreamConfig::new(
            "test".to_string(),
            "/path/to/video.mp4".to_string(),
            "rtsp://localhost:554/live/test".to_string(),
        );
        
        let stream_id = stream.id.clone(); // Get the actual ID that will be used
        state.add_stream(stream).await.unwrap();
        
        // Test initial status
        let status = state.get_stream_status(&stream_id).await.unwrap();
        assert!(!status.is_running);
        
        // Test starting stream
        state.start_stream(&stream_id).await.unwrap();
        let status = state.get_stream_status(&stream_id).await.unwrap();
        assert!(status.is_running);
        
        // Test stopping stream
        state.stop_stream(&stream_id).await.unwrap();
        let status = state.get_stream_status(&stream_id).await.unwrap();
        assert!(!status.is_running);
    }
}
