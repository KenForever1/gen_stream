use std::sync::Arc;
use tokio_tungstenite::tungstenite::http::uri;
use warp::{Filter};
use log::{error, info, warn};
use crate::config::Config;
use crate::state::AppState;
use crate::stream::StreamManager;
use crate::api::routes;
use crate::websocket::websocket_handler;
use crate::error::{AppError, Result};

#[derive(Clone)]
pub struct Server {
    config: Config,
    state: Arc<AppState>,
    stream_manager: Arc<StreamManager>,
}

impl Server {
    pub fn new(config: Config) -> Self {
        let (state, status_rx) = AppState::new();
        let state = Arc::new(state);
        let stream_manager = Arc::new(StreamManager::new(state.clone(), config.ffmpeg.binary_path.to_string_lossy().to_string(), status_rx));
        
        Self {
            config,
            state,
            stream_manager,
        }
    }

    pub async fn run(&self, port: u16) -> Result<()> {
        info!("Starting RTSP Stream Tool server on port {}", port);

        // Initialize state with configuration
        self.state.load_from_config(self.config.streams.clone()).await?;

        // Start stream manager background tasks
        let state = self.state.clone();
        let stream_manager = Arc::clone(&self.stream_manager);
        tokio::spawn(async move {
            // Start system status monitor
            let state_clone = state.clone();
            tokio::spawn(async move {
                let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(5));
                loop {
                    interval.tick().await;
                    if let Err(e) = crate::stream::manager::StreamManager::update_system_status(&state_clone).await {
                        error!("Failed to update system status: {}", e);
                    }
                }
            });

            // Start process monitor
            let processes = stream_manager.processes.clone();
            let state_clone = state.clone();
            tokio::spawn(async move {
                let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(1));
                loop {
                    interval.tick().await;
                    if let Err(e) = crate::stream::manager::StreamManager::monitor_processes(&processes, &state_clone).await {
                        error!("Failed to monitor processes: {}", e);
                    }
                }
            });

            info!("StreamManager background tasks started");
        });

        // Start MediaKit if enabled
        if self.config.mediakit.enabled && self.config.mediakit.auto_start {
            self.start_mediakit().await?;
        }

        // Create routes
        let api_routes = routes(self.state.clone(), self.stream_manager.clone());
        let ws_routes = websocket_handler(self.state.clone());
        
        // CORS configuration
        let cors = warp::cors()
            .allow_any_origin()
            .allow_headers(vec!["content-type"])
            .allow_methods(vec!["GET", "POST", "PUT", "DELETE", "OPTIONS"]);
        
        // for vue frontend
        // // Serve Vue frontend static files from dist directory
        // let static_files = warp::path("assets")
        //     .and(warp::fs::dir("web/dist/assets"))
        //     .map(|reply| reply);
        // // Serve Vue index.html for all other paths (SPA needs specific handling)
        // // For GET requests that aren't handled by other routes, serve index.html
        // let spa = warp::get()
        //     .and(warp::path::end())
        //     .and(warp::fs::file("web/dist/index.html"))
        //     .or(warp::get()
        //         .and(warp::path!("websocket"))
        //         .and(warp::fs::file("web/dist/index.html")))
        //     .or(warp::get()
        //         .and(warp::fs::file("web/dist/index.html")));

        let static_files = warp::path("static")
            .and(warp::fs::dir("web/static"))
            .map(|reply| reply);
            
        // Video file serving - serve video files for preview
        let video_files = warp::path!("api" / "video_files" / ..)
            .and(warp::path::tail())
            .and(warp::fs::dir("web/static"))
            .and_then(|_tail: warp::path::Tail, reply: warp::fs::File| async move {
                let path = reply.path();
                info!("File path: {:?}", path);
                if path.exists() {
                    info!("File exists: {}", path.display());
                    Ok::<_, warp::Rejection>(warp::reply::with_header(reply, "Content-Type", "video/mp4"))
                } else {
                    warn!("File not found: {}", path.display());
                    Err(warp::reject::not_found())
                }
            });

        // Combine all routes with proper priority - static files first
        // for vue frontend
        // let routes = static_files
        //     .or(video_files)
        //     .or(api_routes)
        //     .or(ws_routes)
        //     .or(spa)  // Vue SPA should be last to catch all other routes
        //     .with(cors)
        //     .recover(crate::api::routes::handle_rejection)
        //     .with(warp::log("rtsp_server"));
        
        // Root redirect to web interface
        let root = warp::path::end()
            .and(warp::get())
            .map(|| warp::redirect::found(uri::Uri::from_static("/static/index.html")));


        // Combine all routes with proper priority - static files first
        let routes = static_files
            .or(video_files)
            .or(root)
            .or(api_routes)
            .or(ws_routes)
            .with(cors)
            .recover(crate::api::routes::handle_rejection)
            .with(warp::log("rtsp_server"));

        // Start server
        let addr = ([127, 0, 0, 1], port);
        info!("Server listening on http://{}", port);
        
        warp::serve(routes).run(addr).await;

        Ok(())
    }

    async fn start_mediakit(&self) -> Result<()> {
        info!("Starting MediaKit server...");
        
        // Check if MediaKit is already running
        if self.is_mediakit_running().await {
            info!("MediaKit is already running");
            return Ok(());
        }

        // Start MediaKit using Docker
        let output = tokio::process::Command::new("docker")
            .args(&[
                "run", "-d",
                "-p", &format!("{}:554", self.config.mediakit.rtsp_port),
                "-p", &format!("{}:80", self.config.mediakit.http_port),
                "-p", "8443:443",
                "-p", "8554:554",
                "-p", "10000:10000",
                "-p", "10000:10000/udp",
                "-p", "8000:8000/udp",
                "-p", "9000:9000/udp",
                &self.config.mediakit.docker_image
            ])
            .output()
            .await
            .map_err(|e| AppError::ProcessError(format!("Failed to start MediaKit: {}", e)))?;

        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            return Err(AppError::ProcessError(format!("MediaKit failed to start: {}", error)));
        }

        let container_id = String::from_utf8_lossy(&output.stdout).trim().to_string();
        info!("MediaKit started with container ID: {}", container_id);

        // Wait for MediaKit to be ready
        self.wait_for_mediakit_ready().await?;

        Ok(())
    }

    async fn is_mediakit_running(&self) -> bool {
        // Check if MediaKit HTTP port is accessible
        // let url = format!("http://127.0.0.1:{}/index/api/summary", self.config.mediakit.http_port);
        let url = format!("http://127.0.0.1:{}", self.config.mediakit.http_port);
        
        match reqwest::get(&url).await {
            Ok(response) => response.status().is_success(),
            Err(_) => false,
        }
    }

    async fn wait_for_mediakit_ready(&self) -> Result<()> {
        let mut attempts = 0;
        let max_attempts = 30; // Wait up to 30 seconds

        while attempts < max_attempts {
            if self.is_mediakit_running().await {
                info!("MediaKit is ready");
                self.state.set_mediakit_status(crate::models::MediaKitStatus::Running).await?;
                return Ok(());
            }

            tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
            attempts += 1;
        }

        Err(AppError::ProcessError("MediaKit failed to start within timeout".to_string()))
    }

    pub async fn shutdown(&self) -> Result<()> {
        info!("Shutting down server...");

        // Stop all streams
        self.stream_manager.cleanup().await?;

        // Stop MediaKit if we started it
        if self.config.mediakit.enabled {
            self.stop_mediakit().await?;
        }

        info!("Server shutdown complete");
        Ok(())
    }

    async fn stop_mediakit(&self) -> Result<()> {
        info!("Stopping MediaKit server...");

        // Find and stop MediaKit container
        let output = tokio::process::Command::new("docker")
            .args(&[
                "ps", "-q", "--filter", &format!("ancestor={}", self.config.mediakit.docker_image)
            ])
            .output()
            .await
            .map_err(|e| AppError::ProcessError(format!("Failed to list MediaKit containers: {}", e)))?;

        if output.status.success() {
            let container_ids = String::from_utf8_lossy(&output.stdout);
            for container_id in container_ids.lines() {
                if !container_id.trim().is_empty() {
                    let stop_output = tokio::process::Command::new("docker")
                        .args(&["stop", container_id.trim()])
                        .output()
                        .await
                        .map_err(|e| AppError::ProcessError(format!("Failed to stop container {}: {}", container_id, e)))?;

                    if !stop_output.status.success() {
                        warn!("Failed to stop container {}: {}", container_id, String::from_utf8_lossy(&stop_output.stderr));
                    }
                }
            }
        }

        self.state.set_mediakit_status(crate::models::MediaKitStatus::Stopped).await?;
        info!("MediaKit stopped");
        Ok(())
    }
}

// Graceful shutdown handling
// pub async fn handle_shutdown_signal() {
//     use tokio::signal;

//     tokio::select! {
//         _ = signal::ctrl_c() => {
//             info!("Received Ctrl+C signal");
//         }
//         _ = signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("Failed to setup signal handler") => {
//             info!("Received terminate signal");
//         }
//     }
// }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[tokio::test]
    async fn test_server_creation() {
        let config = Config::default();
        let server = Server::new(config);
        
        // Test that server is created successfully
        assert!(server.state.get_total_streams_count().await == 0);
    }

    #[tokio::test]
    async fn test_mediakit_status_check() {
        let config = Config::default();
        let server = Server::new(config);
        
        // This will likely be false unless MediaKit is actually running
        let is_running = server.is_mediakit_running().await;
        // We don't assert here since it depends on the environment
    }
}
