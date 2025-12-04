use std::sync::Arc;
use warp::{Filter, Reply, Rejection};
use warp::ws::{Message, Ws, WebSocket};
use futures::{SinkExt};
use log::{info, error};
use uuid::Uuid;
use crate::state::AppState;
use crate::websocket::{ConnectionManager, handle_websocket};

pub fn websocket_handler(
    state: Arc<AppState>,
) -> impl Filter<Extract = impl Reply, Error = Rejection> + Clone {
    let manager = Arc::new(ConnectionManager::new());
    
    // Start status broadcast task
    let state_clone = state.clone();
    let manager_clone = manager.clone();
    tokio::spawn(async move {
        start_status_broadcast(state_clone, manager_clone).await;
    });

    warp::path("ws")
        .and(warp::ws())
        .and(warp::any().map(move || manager.clone()))
        .and(warp::any().map(move || state.clone()))
        .map(|ws: Ws, manager: Arc<ConnectionManager>, state: Arc<AppState>| {
            let connection_id = Uuid::new_v4().to_string();
            ws.on_upgrade(move |websocket| {
                handle_websocket(websocket, connection_id, manager, state)
            })
        })
}

async fn start_status_broadcast(
    state: Arc<AppState>,
    manager: Arc<ConnectionManager>,
) {
    use crate::websocket::{
        create_stream_status_message, create_system_status_message
    };

    // Set up status update receiver
    let (status_tx, mut status_rx) = tokio::sync::mpsc::unbounded_channel();
    
    // Subscribe to state updates
    // This is a simplified implementation - in a real app, you'd have a proper subscription system
    let state_clone = state.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(1));
        
        loop {
            tokio::select! {
                _ = interval.tick() => {
                    // Send stream status updates
                    let stream_statuses = state_clone.get_all_stream_status().await;
                    for (stream_id, status) in stream_statuses {
                        let message = create_stream_status_message(stream_id, status);
                        if let Err(e) = status_tx.send(message) {
                            error!("Failed to send stream status update: {}", e);
                        }
                    }

                    // Send system status updates (less frequently)
                    let elapsed = interval.tick().await;
                    if elapsed.elapsed().as_secs() % 5 == 0 {
                        let system_status = state_clone.get_system_status().await;
                        let message = create_system_status_message(system_status);
                        if let Err(e) = status_tx.send(message) {
                            error!("Failed to send system status update: {}", e);
                        }
                    }
                }
            }
        }
    });

    // Handle broadcasting messages
    while let Some(message) = status_rx.recv().await {
        if let Err(e) = manager.broadcast(message).await {
            error!("Failed to broadcast message: {}", e);
        }
    }
}

// WebSocket upgrade handler
pub async fn ws_upgrade(
    ws: WebSocket,
    connection_id: String,
    manager: Arc<ConnectionManager>,
    state: Arc<AppState>,
) {
    info!("WebSocket connection established: {}", connection_id);
    
    handle_websocket(ws, connection_id, manager, state).await;
}

// Send initial data to new connections
async fn send_initial_data(
    ws_sender: &mut futures::stream::SplitSink<WebSocket, Message>,
    state: &AppState,
) -> Result<(), Box<dyn std::error::Error>> {
    use crate::websocket::{
        create_stream_status_message, create_system_status_message
    };
    
    // Send all current stream statuses
    let stream_statuses = state.get_all_stream_status().await;
    for (stream_id, status) in stream_statuses {
        let message = create_stream_status_message(stream_id, status);
        let json = serde_json::to_string(&message)?;
        ws_sender.send(Message::text(json)).await?;
    }
    
    // Send current system status
    let system_status = state.get_system_status().await;
    let message = create_system_status_message(system_status);
    let json = serde_json::to_string(&message)?;
    ws_sender.send(Message::text(json)).await?;
    
    Ok(())
}

// Handle WebSocket ping/pong for connection health
async fn handle_ping_pong(
    ws_sender: &mut futures::stream::SplitSink<WebSocket, Message>,
) -> Result<(), Box<dyn std::error::Error>> {
    ws_sender.send(Message::ping(vec![])).await?;
    Ok(())
}

// Handle WebSocket close
async fn handle_close(
    ws_sender: &mut futures::stream::SplitSink<WebSocket, Message>,
) -> Result<(), Box<dyn std::error::Error>> {
    ws_sender.send(Message::close()).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppState;

    #[tokio::test]
    async fn test_websocket_handler_creation() {
        let (state, _rx) = AppState::new();
        let _handler = websocket_handler(Arc::new(state));
        // Handler creation should not panic
    }
}
