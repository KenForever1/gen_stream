use std::sync::Arc;
use warp::{Reply, Rejection};
use serde_json::Value;
use log::{info, debug, error, warn};
use crate::models::{ CreateStreamRequest, UpdateStreamRequest, ApiResponse, VideoMetadata, StreamConfig};
use crate::state::AppState;
use crate::error::{AppError, Result};
use crate::stream::StreamManager;
use tokio::fs;
use std::path::{Path, PathBuf};
// use uuid::Uuid;
// use futures::TryStreamExt;
use percent_encoding;

pub struct ApiHandlers {
    state: Arc<AppState>,
    stream_manager: Arc<StreamManager>,
}

// Standalone handler functions that can be used directly with Warp

// GET /api/streams - Get all streams
pub async fn get_streams(
    state: Arc<AppState>,
) -> std::result::Result<impl Reply, Rejection> {
    debug!("Getting all streams");
    
    let streams = state.get_all_streams().await;
    Ok(warp::reply::json(&ApiResponse::success(streams)))
}

// GET /api/streams/{id} - Get specific stream
pub async fn get_stream(stream_id: String, state: Arc<AppState>) -> std::result::Result<Box<dyn Reply>, Rejection> {
    // Decode URL-encoded stream ID
    let decoded_id = match percent_encoding::percent_decode_str(&stream_id)
        .decode_utf8() {
        Ok(decoded) => decoded.to_string(),
        Err(_) => {
            return Err(warp::reject::custom(AppError::BadRequest(format!("Invalid stream ID encoding: {}", stream_id))));
        }
    };

    debug!("Getting stream: {} (decoded from: {})", decoded_id, stream_id);
    
    match state.get_stream(&decoded_id).await {
        Some(stream) => Ok(Box::new(warp::reply::json(&ApiResponse::success(stream)))),
        None => Err(warp::reject::custom(AppError::NotFound(format!("Stream {} not found", decoded_id))))
    }
}

// POST /api/streams - Create new stream
pub async fn create_stream(request: CreateStreamRequest, state: Arc<AppState>) -> std::result::Result<Box<dyn Reply>, Rejection> {
    info!("Creating new stream: {}", request.name);
    
    // Validate request
    if request.name.is_empty() {
        return Err(warp::reject::custom(AppError::BadRequest("Stream name cannot be empty".to_string())));
    }
    if request.video_path.is_empty() {
        return Err(warp::reject::custom(AppError::BadRequest("Video path cannot be empty".to_string())));
    }
    if request.rtsp_url.is_empty() {
        return Err(warp::reject::custom(AppError::BadRequest("RTSP URL cannot be empty".to_string())));
    }

    // Check if video file exists
    if !tokio::fs::metadata(&request.video_path).await.is_ok() {
        return Err(warp::reject::custom(AppError::BadRequest(format!("Video file not found: {}", request.video_path))));
    }
    // Create stream in state
    let stream_config = StreamConfig {
        id: request.name.clone(),
        name: request.name,
        video_path: request.video_path,
        rtsp_url: request.rtsp_url,
        codec: request.codec,
        bitrate: request.bitrate,
        resolution: request.resolution,
        loop_count: request.loop_count,
        enabled: true, // Default to enabled
        ..Default::default()
    };
    
    let stream_id = stream_config.id.clone();
    match state.add_stream(stream_config).await {
        Ok(_) => {
            let stream = state.get_stream(&stream_id).await.unwrap();
            Ok(Box::new(warp::reply::json(&ApiResponse::success(stream))))
        },
        Err(e) => Err(warp::reject::custom(e))
    }
}

// PUT /api/streams/{id} - Update stream
pub async fn update_stream(stream_id: String, request: UpdateStreamRequest, state: Arc<AppState>) -> std::result::Result<Box<dyn Reply>, Rejection> {
    // Decode URL-encoded stream ID
    let decoded_id = match percent_encoding::percent_decode_str(&stream_id)
        .decode_utf8() {
        Ok(decoded) => decoded.to_string(),
        Err(_) => {
            return Err(warp::reject::custom(AppError::BadRequest(format!("Invalid stream ID encoding: {}", stream_id))));
        }
    };

    info!("Updating stream: {} (decoded from: {})", decoded_id, stream_id);
    
    // Get existing stream
    let mut stream = state.get_stream(&decoded_id).await
        .ok_or_else(|| warp::reject::custom(AppError::NotFound(format!("Stream {} not found", decoded_id))))?;
    
    // Update fields
    if let Some(name) = request.name {
        stream.name = name;
    }
    if let Some(video_path) = request.video_path {
        stream.video_path = video_path;
    }
    if let Some(rtsp_url) = request.rtsp_url {
        stream.rtsp_url = rtsp_url;
    }
    if let Some(codec) = request.codec {
        stream.codec = Some(codec);
    }
    if let Some(bitrate) = request.bitrate {
        stream.bitrate = Some(bitrate);
    }
    if let Some(resolution) = request.resolution {
        stream.resolution = Some(resolution);
    }
    if let Some(loop_count) = request.loop_count {
        stream.loop_count = Some(loop_count);
    }
    if let Some(enabled) = request.enabled {
        stream.enabled = enabled;
    }
    
    match state.update_stream(stream).await {
        Ok(true) => {
            let updated_stream = state.get_stream(&stream_id).await.unwrap();
            Ok(Box::new(warp::reply::json(&ApiResponse::success(updated_stream))))
        },
        Ok(false) => Err(warp::reject::custom(AppError::NotFound(format!("Stream {} not found", stream_id)))),
        Err(e) => Err(warp::reject::custom(e))
    }
}

// DELETE /api/streams/{id} - Delete stream
pub async fn delete_stream(stream_id: String, state: Arc<AppState>) -> std::result::Result<Box<dyn Reply>, Rejection> {
    // Decode URL-encoded stream ID
    let decoded_id = match percent_encoding::percent_decode_str(&stream_id)
        .decode_utf8() {
        Ok(decoded) => decoded.to_string(),
        Err(_) => {
            return Err(warp::reject::custom(AppError::BadRequest(format!("Invalid stream ID encoding: {}", stream_id))));
        }
    };

    info!("Deleting stream: {} (decoded from: {})", decoded_id, stream_id);
    
    match state.remove_stream(&decoded_id).await {
        Ok(Some(_)) => Ok(Box::new(warp::reply::json(&ApiResponse::success("Stream deleted successfully")))),
        Ok(None) => Err(warp::reject::custom(AppError::NotFound(format!("Stream {} not found", decoded_id)))),
        Err(e) => Err(warp::reject::custom(e))
    }
}

// POST /api/streams/{id}/start - Start stream
pub async fn start_stream(stream_id: String, stream_manager: Arc<StreamManager>) -> std::result::Result<Box<dyn Reply>, Rejection> {
    // Decode URL-encoded stream ID
    let decoded_id = match percent_encoding::percent_decode_str(&stream_id)
        .decode_utf8() {
        Ok(decoded) => decoded.to_string(),
        Err(_) => {
            return Err(warp::reject::custom(AppError::BadRequest(format!("Invalid stream ID encoding: {}", stream_id))));
        }
    };

    info!("Starting stream: {} (decoded from: {})", decoded_id, stream_id);
    
    match stream_manager.start_stream(&decoded_id).await {
        Ok(_) => Ok(Box::new(warp::reply::json(&ApiResponse::success("Stream started successfully")))),
        Err(e) => Err(warp::reject::custom(e))
    }
}

// POST /api/streams/{id}/stop - Stop stream
pub async fn stop_stream(stream_id: String, stream_manager: Arc<StreamManager>) -> std::result::Result<Box<dyn Reply>, Rejection> {
    // Decode URL-encoded stream ID
    let decoded_id = match percent_encoding::percent_decode_str(&stream_id)
        .decode_utf8() {
        Ok(decoded) => decoded.to_string(),
        Err(_) => {
            return Err(warp::reject::custom(AppError::BadRequest(format!("Invalid stream ID encoding: {}", stream_id))));
        }
    };

    info!("Stopping stream: {} (decoded from: {})", decoded_id, stream_id);
    
    match stream_manager.stop_stream(&decoded_id).await {
        Ok(_) => Ok(Box::new(warp::reply::json(&ApiResponse::success("Stream stopped successfully")))),
        Err(e) => Err(warp::reject::custom(e))
    }
}

// POST /api/streams/{id}/restart - Restart stream
pub async fn restart_stream(stream_id: String, stream_manager: Arc<StreamManager>) -> std::result::Result<Box<dyn Reply>, Rejection> {
    // Decode URL-encoded stream ID
    let decoded_id = match percent_encoding::percent_decode_str(&stream_id)
        .decode_utf8() {
        Ok(decoded) => decoded.to_string(),
        Err(_) => {
            return Err(warp::reject::custom(AppError::BadRequest(format!("Invalid stream ID encoding: {}", stream_id))));
        }
    };

    info!("Restarting stream: {} (decoded from: {})", decoded_id, stream_id);
    
    match stream_manager.restart_stream(&decoded_id).await {
        Ok(_) => Ok(Box::new(warp::reply::json(&ApiResponse::success("Stream restarted successfully")))),
        Err(e) => Err(warp::reject::custom(e))
    }
}

// GET /api/streams/{id}/status - Get stream status
pub async fn get_stream_status(stream_id: String, state: Arc<AppState>) -> std::result::Result<Box<dyn Reply>, Rejection> {
    // Decode URL-encoded stream ID
    let decoded_id = match percent_encoding::percent_decode_str(&stream_id)
        .decode_utf8() {
        Ok(decoded) => decoded.to_string(),
        Err(_) => {
            return Err(warp::reject::custom(AppError::BadRequest(format!("Invalid stream ID encoding: {}", stream_id))));
        }
    };

    debug!("Getting stream status: {} (decoded from: {})", decoded_id, stream_id);
    
    match state.get_stream_status(&decoded_id).await {
        Some(status) => Ok(Box::new(warp::reply::json(&ApiResponse::success(status)))),
        None => Err(warp::reject::custom(AppError::NotFound(format!("Stream {} not found", decoded_id))))
    }
}

// GET /api/streams/{id}/logs - Get stream logs
pub async fn get_stream_logs(stream_id: String, stream_manager: Arc<StreamManager>) -> std::result::Result<impl Reply, Rejection> {
    // Decode URL-encoded stream ID
    let decoded_id = match percent_encoding::percent_decode_str(&stream_id)
        .decode_utf8() {
        Ok(decoded) => decoded.to_string(),
        Err(_) => {
            return Err(warp::reject::custom(AppError::BadRequest(format!("Invalid stream ID encoding: {}", stream_id))));
        }
    };

    debug!("Getting stream logs: {} (decoded from: {})", decoded_id, stream_id);
    
    match stream_manager.get_stream_logs(&decoded_id).await {
        Ok(logs) => Ok(warp::reply::json(&ApiResponse::success(logs))),
        Err(e) => Err(warp::reject::custom(e))
    }
}

// GET /api/system/status - Get system status
pub async fn get_system_status(state: Arc<AppState>) -> std::result::Result<impl Reply, Rejection> {
    debug!("Getting system status");
    
    let status = state.get_system_status().await;
    Ok(warp::reply::json(&ApiResponse::success(status)))
}

// GET /api/videos/metadata - Get video metadata
pub async fn get_video_metadata(params: std::collections::HashMap<String, String>) -> std::result::Result<impl Reply, Rejection> {
    let video_path = params.get("path")
        .ok_or_else(|| warp::reject::custom(AppError::BadRequest("Missing video path parameter".to_string())))?
        .clone();
        
    debug!("Getting video metadata: {}", video_path);
    
    // Check if file exists
    if !tokio::fs::metadata(&video_path).await.is_ok() {
        return Err(warp::reject::custom(AppError::BadRequest(format!("Video file not found: {}", video_path))));
    }

    // Extract metadata using ffprobe
    let metadata = extract_video_metadata(&video_path).await
        .map_err(|e| warp::reject::custom(AppError::StreamError(format!("Failed to extract video metadata: {}", e))))?;
    
    Ok(warp::reply::json(&ApiResponse::success(metadata)))
}

impl ApiHandlers {
    pub fn new(state: Arc<AppState>, stream_manager: Arc<StreamManager>) -> Self {
        Self {
            state,
            stream_manager,
        }
    }
}

// Standalone function for video metadata extraction
async fn extract_video_metadata(video_path: &str) -> Result<VideoMetadata> {
    use std::process::Command;
    
    let output = Command::new("ffprobe")
        .args(&[
            "-v", "quiet",
            "-print_format", "json",
            "-show_format",
            "-show_streams",
            video_path
        ])
        .output()
        .map_err(|e| AppError::ProcessError(format!("Failed to run ffprobe: {}", e)))?;

    if !output.status.success() {
        return Err(AppError::ProcessError("ffprobe failed".to_string()));
    }

    let json: Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| AppError::JsonError(e))?;

    // Extract video stream info
    let streams = json.get("streams").and_then(|s| s.as_array())
        .ok_or_else(|| AppError::ProcessError("No streams found".to_string()))?;

    let video_stream = streams.iter()
        .find(|s| s.get("codec_type").and_then(|t| t.as_str()) == Some("video"))
        .ok_or_else(|| AppError::ProcessError("No video stream found".to_string()))?;

    let format = json.get("format")
        .ok_or_else(|| AppError::ProcessError("No format info found".to_string()))?;

    let duration = format.get("duration")
        .and_then(|d| d.as_str())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0);

    let file_size = format.get("size")
        .and_then(|s| s.as_str())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);

    let width = video_stream.get("width")
        .and_then(|w| w.as_u64())
        .unwrap_or(0) as u32;

    let height = video_stream.get("height")
        .and_then(|h| h.as_u64())
        .unwrap_or(0) as u32;

    let fps = video_stream.get("r_frame_rate")
        .and_then(|r| r.as_str())
        .and_then(|s| {
            let parts: Vec<&str> = s.split('/').collect();
            if parts.len() == 2 {
                let num: f64 = parts[0].parse().unwrap_or(0.0);
                let den: f64 = parts[1].parse().unwrap_or(1.0);
                Some(num / den)
            } else {
                None
            }
        })
        .unwrap_or(0.0);

    let bitrate = format.get("bit_rate")
        .and_then(|b| b.as_str())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0) as u64;

    let codec = video_stream.get("codec_name")
        .and_then(|c| c.as_str())
        .unwrap_or("unknown")
        .to_string();

    let format_name = format.get("format_name")
        .and_then(|f| f.as_str())
        .unwrap_or("unknown")
        .to_string();

    Ok(VideoMetadata {
        duration,
        width,
        height,
        fps,
        bitrate,
        codec,
        format: format_name,
        file_size,
    })
}

// POST /api/files/upload - Upload file (simplified version for now)
pub async fn upload_file(
    _upload: warp::multipart::FormData,
    _state: Arc<AppState>,
) -> std::result::Result<impl Reply, Rejection> {
    info!("Processing file upload");
    
    // For now, create a simple test file to demonstrate the API
    let final_filename = "uploaded_file.mp4";
    let original_filename = "test_file.mp4";
    let file_bytes = b"test file content - this is a placeholder for actual file upload";
    
    // Create upload directory if it doesn't exist
    let upload_dir = Path::new("uploads/videos");
    fs::create_dir_all(upload_dir).await
        .map_err(|e| {
            warp::reject::custom(AppError::IoError(e))
        })?;
    
    // Determine final file path
    let final_path: PathBuf = upload_dir.join(final_filename);
    
    // Write file to disk
    fs::write(&final_path, file_bytes).await
        .map_err(|e| {
            warp::reject::custom(AppError::IoError(e))
        })?;
    
    // Generate relative path for response
    let relative_path = final_path
        .strip_prefix(".")
        .unwrap_or(&final_path)
        .to_string_lossy()
        .to_string();
    
    info!("File uploaded successfully: {}", relative_path);
    
    let response = serde_json::json!({
        "success": true,
        "path": relative_path,
        "original_filename": original_filename,
        "size": file_bytes.len()
    });
    
    Ok(warp::reply::json(&ApiResponse::success(response)))
}

// Config management handlers

// GET /api/config/streams - Get current streams configuration
pub async fn get_streams_config(
    state: Arc<AppState>,
) -> std::result::Result<impl Reply, Rejection> {
    debug!("Getting streams configuration");
    
    let streams = state.get_all_streams().await;
    let config = crate::config::Config {
        streams,
        ..crate::config::Config::default()
    };
    
    Ok(warp::reply::json(&ApiResponse::success(config)))
}

// POST /api/config/streams/save - Save streams configuration
pub async fn save_streams_config(
    state: Arc<AppState>,
) -> std::result::Result<impl Reply, Rejection> {
    debug!("Saving streams configuration");
    
    let streams = state.get_all_streams().await;
    let config = crate::config::Config {
        streams,
        ..crate::config::Config::default()
    };
    
    // Save to streams.toml
    let streams_config_path = "config/streams.toml";
    
    if let Err(e) = config.save_streams(streams_config_path).await {
        error!("Failed to save streams configuration: {}", e);
        return Err(warp::reject::custom(AppError::ConfigError(
            format!("Failed to save streams configuration: {}", e)
        )));
    }
    
    info!("Streams configuration saved successfully to {}", streams_config_path);
    
    let response = serde_json::json!({
        "message": "Streams configuration saved successfully",
        "path": streams_config_path,
        "stream_count": config.streams.len()
    });
    
    Ok(warp::reply::json(&ApiResponse::success(response)))
}

// POST /api/config/streams/load - Load streams configuration
pub async fn load_streams_config(
    state: Arc<AppState>,
) -> std::result::Result<impl Reply, Rejection> {
    debug!("Loading streams configuration");
    
    // Load from streams.toml
    let streams_config_path = "config/streams.toml";
    let mut current_config = crate::config::Config::default();
    
    if let Err(e) = current_config.load_streams(streams_config_path).await {
        error!("Failed to load streams configuration: {}", e);
        return Err(warp::reject::custom(AppError::ConfigError(
            format!("Failed to load streams configuration: {}", e)
        )));
    }
    
    // Load streams into state
    if let Err(e) = state.load_from_config(current_config.streams.clone()).await {
        error!("Failed to load streams into state: {}", e);
        return Err(warp::reject::custom(AppError::StreamError(
            format!("Failed to load streams into state: {}", e)
        )));
    }
    
    info!("Loaded {} streams from configuration", current_config.streams.len());
    
    let response = serde_json::json!({
        "message": "Streams configuration loaded successfully",
        "path": streams_config_path,
        "stream_count": current_config.streams.len()
    });
    
    Ok(warp::reply::json(&ApiResponse::success(response)))
}

// POST /api/config/streams/reset - Reset streams configuration
pub async fn reset_streams_config(
    state: Arc<AppState>,
) -> std::result::Result<impl Reply, Rejection> {
    debug!("Resetting streams configuration");
    
    // Clear all streams from state
    let current_streams = state.get_all_streams().await;
    for stream in current_streams {
        if let Err(e) = state.remove_stream(&stream.id).await {
            warn!("Failed to remove stream {}: {}", stream.id, e);
        }
    }
    
    // Delete streams configuration file if it exists
    let streams_config_path = "config/streams.toml";
    if std::path::Path::new(streams_config_path).exists() {
        if let Err(e) = tokio::fs::remove_file(streams_config_path).await {
            warn!("Failed to delete streams configuration file: {}", e);
        }
    }
    
    info!("Streams configuration reset successfully");
    
    let response = serde_json::json!({
        "message": "Streams configuration reset successfully",
        "remaining_streams": state.get_all_streams().await.len()
    });
    
    Ok(warp::reply::json(&ApiResponse::success(response)))
}