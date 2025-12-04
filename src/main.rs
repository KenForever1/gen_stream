use clap::Parser;
use log::{info, error, warn};
use rtsp_stream_tool::{config::Config, server::Server};
use std::process;
use tokio::signal;

#[derive(Parser)]
#[command(name = "rtsp-server")]
#[command(about = "A cross-platform RTSP streaming tool for video files")]
struct Args {
    /// Configuration file path
    #[arg(short, long, default_value = "config.toml")]
    config: String,
    
    /// Log level (trace, debug, info, warn, error)
    #[arg(short, long, default_value = "info")]
    log_level: String,
    
    /// Web server port
    #[arg(short, long, default_value = "8080")]
    port: u16,
}

#[tokio::main]
async fn main() {
    let args = Args::parse();
    
    // Initialize logging
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(&args.log_level))
        .init();
    
    info!("Starting RTSP Stream Tool v0.1.0");
    
    // Load configuration
    let config = match Config::load(&args.config).await {
        Ok(config) => config,
        Err(e) => {
            error!("Failed to load configuration: {}", e);
            process::exit(1);
        }
    };
    
    // 尝试加载独立的流配置文件
    let streams_config_path = "config/streams.toml";
    let mut config_with_streams = config.clone();
    
    if let Err(e) = config_with_streams.load_streams(streams_config_path).await {
        warn!("Failed to load streams configuration from {}: {}", streams_config_path, e);
        info!("Using default stream configuration");
    }
    
    // Start server
    let server = Server::new(config_with_streams);
    
    // Set up signal handling for graceful shutdown
    let server_clone = server.clone();
    let shutdown_signal = tokio::spawn(async move {
        #[cfg(unix)]
        {
            let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("Failed to setup signal handler");
            tokio::select! {
                _ = signal::ctrl_c() => {
                    info!("Received Ctrl+C signal, shutting down gracefully...");
                    if let Err(e) = server_clone.shutdown().await {
                        error!("Error during shutdown: {}", e);
                    }
                }
                _ = sigterm.recv() => {
                    info!("Received terminate signal, shutting down gracefully...");
                    if let Err(e) = server_clone.shutdown().await {
                        error!("Error during shutdown: {}", e);
                    }
                }
            }
        }
        
        #[cfg(not(unix))]
        {
            if let Err(e) = signal::ctrl_c().await {
                error!("Failed to listen for Ctrl+C signal: {}", e);
            } else {
                info!("Received Ctrl+C signal, shutting down gracefully...");
                if let Err(e) = server_clone.shutdown().await {
                    error!("Error during shutdown: {}", e);
                }
            }
        }
    });
    
    // Start server and wait for shutdown signal
    tokio::select! {
        result = server.run(args.port) => {
            match result {
                Ok(_) => {
                    info!("Server completed normally");
                }
                Err(e) => {
                    error!("Server error: {}", e);
                    process::exit(1);
                }
            }
        }
        _ = shutdown_signal => {
            info!("Shutdown signal received, terminating...");
        }
    }
    
    info!("RTSP Stream Tool shutdown complete");
}