use std::sync::Arc;
use warp::{Filter, Reply, Rejection};
use crate::api::handlers;
use crate::state::AppState;
use crate::stream::StreamManager;
use crate::models::{CreateStreamRequest, UpdateStreamRequest};
use crate::error::AppError;

pub fn routes(
    state: Arc<AppState>,
    stream_manager: Arc<StreamManager>,
) -> impl Filter<Extract = impl Reply, Error = Rejection> + Clone {
    // CORS headers
    let cors = warp::cors()
        .allow_any_origin()
        .allow_headers(vec!["content-type"])
        .allow_methods(vec!["GET", "POST", "PUT", "DELETE", "OPTIONS"]);

    // API routes with /api prefix
    let api = warp::path("api");

    // Create shared state filters that can be reused
    let state_filter = warp::any().map(move || state.clone());
    let stream_manager_filter = warp::any().map(move || stream_manager.clone());

    // Stream routes
    let streams = api.and(warp::path("streams"));
    
    // GET /api/streams - Get all streams
    let get_streams = streams
        .and(warp::path::end())
        .and(warp::get())
        .and(state_filter.clone())
        .and_then(handlers::get_streams);

    // POST /api/streams - Create stream
    let create_stream = streams
        .and(warp::path::end())
        .and(warp::post())
        .and(warp::body::json::<CreateStreamRequest>())
        .and(state_filter.clone())
        .and_then(handlers::create_stream);

    // Stream-specific routes
    let stream = streams.and(warp::path::param::<String>());

    // GET /api/streams/{id} - Get specific stream
    let get_stream = stream
        .and(warp::path::end())
        .and(warp::get())
        .and(state_filter.clone())
        .and_then(handlers::get_stream);

    // PUT /api/streams/{id} - Update stream
    let update_stream = stream
        .and(warp::path::end())
        .and(warp::put())
        .and(warp::body::json::<UpdateStreamRequest>())
        .and(state_filter.clone())
        .and_then(handlers::update_stream);

    // DELETE /api/streams/{id} - Delete stream
    let delete_stream = stream
        .and(warp::path::end())
        .and(warp::delete())
        .and(state_filter.clone())
        .and_then(handlers::delete_stream);

    // Stream control routes
    let stream_control = stream;

    // POST /api/streams/{id}/start - Start stream
    let start_stream = stream_control
        .and(warp::path("start"))
        .and(warp::path::end())
        .and(warp::post())
        .and(stream_manager_filter.clone())
        .and_then(handlers::start_stream);

    // POST /api/streams/{id}/stop - Stop stream
    let stop_stream = stream_control
        .and(warp::path("stop"))
        .and(warp::path::end())
        .and(warp::post())
        .and(stream_manager_filter.clone())
        .and_then(handlers::stop_stream);

    // POST /api/streams/{id}/restart - Restart stream
    let restart_stream = stream_control
        .and(warp::path("restart"))
        .and(warp::path::end())
        .and(warp::post())
        .and(stream_manager_filter.clone())
        .and_then(handlers::restart_stream);

    // GET /api/streams/{id}/status - Get stream status
    let get_stream_status = stream_control
        .and(warp::path("status"))
        .and(warp::path::end())
        .and(warp::get())
        .and(state_filter.clone())
        .and_then(handlers::get_stream_status);

    // GET /api/streams/{id}/logs - Get stream logs
    let get_stream_logs = stream_control
        .and(warp::path("logs"))
        .and(warp::path::end())
        .and(warp::get())
        .and(stream_manager_filter.clone())
        .and_then(handlers::get_stream_logs);

    // System routes
    let system = api.and(warp::path("system"));

    // GET /api/system/status - Get system status
    let get_system_status = system
        .and(warp::path("status"))
        .and(warp::path::end())
        .and(warp::get())
        .and(state_filter.clone())
        .and_then(handlers::get_system_status);

    // Video routes
    let videos = api.and(warp::path("videos"));

    // GET /api/videos/metadata - Get video metadata
    let get_video_metadata = videos
        .and(warp::path("metadata"))
        .and(warp::path::end())
        .and(warp::get())
        .and(warp::query::<std::collections::HashMap<String, String>>())
        .and_then(handlers::get_video_metadata);

    // Config routes
    let config = api.and(warp::path("config"));

    // GET /api/config/streams - Get current streams configuration
    let get_streams_config = config
        .and(warp::path("streams"))
        .and(warp::path::end())
        .and(warp::get())
        .and(state_filter.clone())
        .and_then(handlers::get_streams_config);

    // POST /api/config/streams/save - Save streams configuration
    let save_streams_config = config
        .and(warp::path("streams"))
        .and(warp::path("save"))
        .and(warp::path::end())
        .and(warp::post())
        .and(state_filter.clone())
        .and_then(handlers::save_streams_config);

    // POST /api/config/streams/load - Load streams configuration
    let load_streams_config = config
        .and(warp::path("streams"))
        .and(warp::path("load"))
        .and(warp::path::end())
        .and(warp::post())
        .and(state_filter.clone())
        .and_then(handlers::load_streams_config);

    // POST /api/config/streams/reset - Reset streams configuration
    let reset_streams_config = config
        .and(warp::path("streams"))
        .and(warp::path("reset"))
        .and(warp::path::end())
        .and(warp::post())
        .and(state_filter.clone())
        .and_then(handlers::reset_streams_config);

    // File routes
    let files = api.and(warp::path("files"));

    // POST /api/files/upload - Upload file
    let upload_file = files
        .and(warp::path("upload"))
        .and(warp::path::end())
        .and(warp::post())
        .and(warp::multipart::form().max_length(100 * 1024 * 1024)) // 100MB limit
        .and(state_filter.clone())
        .and_then(handlers::upload_file);

    // Static file serving for uploads
    let upload_files = warp::path("uploads")
        .and(warp::fs::dir("uploads"));

    // Static file serving for web assets
    let web_files = warp::path("static")
        .and(warp::fs::dir("web/static"));

    // Health check
    let health = api
        .and(warp::path("health"))
        .and(warp::path::end())
        .and(warp::get())
        .map(|| {
            warp::reply::json(&serde_json::json!({
                "status": "ok",
                "timestamp": chrono::Utc::now()
            }))
        });

    // Combine routes step by step
    let routes = get_streams
        .or(create_stream)
        .or(get_stream)
        .or(update_stream)
        .or(delete_stream)
        .or(start_stream)
        .or(stop_stream)
        .or(restart_stream)
        .or(get_stream_status)
        .or(get_stream_logs)
        .or(get_system_status)
        .or(get_video_metadata)
        .or(get_streams_config)
        .or(save_streams_config)
        .or(load_streams_config)
        .or(reset_streams_config)
        .or(upload_file)
        .or(upload_files)
        .or(web_files)
        .or(health)
        .with(cors);

    routes
}

// Custom rejection handler - make it public
pub async fn handle_rejection(err: Rejection) -> Result<impl Reply, Rejection> {
    if let Some(app_err) = err.find::<AppError>() {
        let (code, message) = match app_err {
            AppError::NotFound(msg) => (warp::http::StatusCode::NOT_FOUND, msg.clone()),
            AppError::BadRequest(msg) => (warp::http::StatusCode::BAD_REQUEST, msg.clone()),
            AppError::ConfigError(msg) => (warp::http::StatusCode::INTERNAL_SERVER_ERROR, msg.clone()),
            AppError::StreamError(msg) => (warp::http::StatusCode::INTERNAL_SERVER_ERROR, msg.clone()),
            AppError::ProcessError(msg) => (warp::http::StatusCode::INTERNAL_SERVER_ERROR, msg.clone()),
            AppError::JsonError(msg) => (warp::http::StatusCode::BAD_REQUEST, format!("JSON error: {}", msg)),
            AppError::IoError(msg) => (warp::http::StatusCode::INTERNAL_SERVER_ERROR, format!("IO error: {}", msg)),
            AppError::InternalError(msg) => (warp::http::StatusCode::INTERNAL_SERVER_ERROR, msg.clone()),
        };

        let json = warp::reply::json(&serde_json::json!({
            "error": message,
            "status": code.as_u16()
        }));

        Ok(warp::reply::with_status(json, code))
    } else if err.is_not_found() {
        let json = warp::reply::json(&serde_json::json!({
            "error": "Not Found",
            "status": 404
        }));
        Ok(warp::reply::with_status(json, warp::http::StatusCode::NOT_FOUND))
    } else if let Some(_) = err.find::<warp::filters::body::BodyDeserializeError>() {
        let json = warp::reply::json(&serde_json::json!({
            "error": "Invalid Request Body",
            "status": 400
        }));
        Ok(warp::reply::with_status(json, warp::http::StatusCode::BAD_REQUEST))
    } else if let Some(_) = err.find::<warp::filters::cors::CorsForbidden>() {
        let json = warp::reply::json(&serde_json::json!({
            "error": "CORS Forbidden",
            "status": 403
        }));
        Ok(warp::reply::with_status(json, warp::http::StatusCode::FORBIDDEN))
    } else {
        let json = warp::reply::json(&serde_json::json!({
            "error": "Internal Server Error",
            "status": 500
        }));
        Ok(warp::reply::with_status(json, warp::http::StatusCode::INTERNAL_SERVER_ERROR))
    }
}