use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{RwLock, mpsc};
use warp::filters::ws::WebSocket;
use warp::ws::{Message};
use futures::{SinkExt, StreamExt};
use log::{debug, info, error, warn};
use serde_json;
use crate::state::AppState;
use crate::models::{WebSocketMessage, MessageType, StreamStatus, SystemStatus};
use crate::error::{AppError, Result};

pub mod handler;
pub mod broadcaster;

pub use handler::websocket_handler;
pub use broadcaster::Broadcaster;

// WebSocket connection manager
pub struct ConnectionManager {
    connections: Arc<RwLock<HashMap<String, mpsc::UnboundedSender<Message>>>>,
    broadcaster: Arc<Broadcaster>,
}

impl ConnectionManager {
    pub fn new() -> Self {
        Self {
            connections: Arc::new(RwLock::new(HashMap::new())),
            broadcaster: Arc::new(Broadcaster::new()),
        }
    }

    pub async fn add_connection(&self, id: String, sender: mpsc::UnboundedSender<Message>) {
        let mut connections = self.connections.write().await;
        connections.insert(id, sender);
        debug!("Added WebSocket connection. Total connections: {}", connections.len());
    }

    pub async fn remove_connection(&self, id: &str) {
        let mut connections = self.connections.write().await;
        connections.remove(id);
        debug!("Removed WebSocket connection {}. Total connections: {}", id, connections.len());
    }

    pub async fn broadcast(&self, message: WebSocketMessage) -> Result<()> {
        let json = serde_json::to_string(&message)
            .map_err(|e| AppError::JsonError(e))?;
        
        self.broadcaster.broadcast(Message::text(json)).await
    }

    pub async fn get_connection_count(&self) -> usize {
        let connections = self.connections.read().await;
        connections.len()
    }
}

// WebSocket message handler
pub async fn handle_websocket(
    ws: WebSocket,
    connection_id: String,
    manager: Arc<ConnectionManager>,
    state: Arc<AppState>,
) {
    info!("New WebSocket connection: {}", connection_id);

    // Split the WebSocket into a sender and receiver
    let (mut ws_sender, mut ws_receiver) = ws.split();
    
    // Create a channel for this connection
    let (tx, mut rx) = mpsc::unbounded_channel::<Message>();
    
    // Add connection to manager
    manager.add_connection(connection_id.clone(), tx).await;

    // Handle messages from this connection
    let manager_clone = manager.clone();
    let state_clone = state.clone();
    let connection_id_clone = connection_id.clone();
    
    let receive_task = tokio::spawn(async move {
        while let Some(result) = ws_receiver.next().await {
            match result {
                Ok(msg) => {
                    if let Err(e) = handle_client_message(msg, &connection_id_clone, &manager_clone, &state_clone).await {
                        error!("Error handling client message: {}", e);
                    }
                }
                Err(e) => {
                    warn!("WebSocket error for connection {}: {}", connection_id_clone, e);
                    break;
                }
            }
        }
    });

    // Handle messages to this connection
    let send_task = tokio::spawn(async move {
        while let Some(message) = rx.recv().await {
            if ws_sender.send(message).await.is_err() {
                break;
            }
        }
    });

    // Wait for either task to complete
    tokio::select! {
        _ = receive_task => {},
        _ = send_task => {},
    }

    // Remove connection when done
    manager.remove_connection(&connection_id).await;
    info!("WebSocket connection closed: {}", connection_id);
}

// Handle incoming messages from clients
async fn handle_client_message(
    msg: Message,
    connection_id: &str,
    manager: &ConnectionManager,
    state: &AppState,
) -> Result<()> {
    let _ = state;
    let _ = manager;
    if msg.is_text() {
        let text = msg.to_str()
            .map_err(|_| AppError::BadRequest("Invalid UTF-8 message".to_string()))?;
        
        debug!("Received message from {}: {}", connection_id, text);
        
        // Parse the message
        let message: WebSocketMessage = serde_json::from_str(text)
            .map_err(|e| AppError::JsonError(e))?;
        
        match message.message_type {
            MessageType::StreamStatusUpdate { stream_id: _, status: _ } => {
                // This is typically sent from server to client, not client to server
                warn!("Received unexpected StreamStatusUpdate from client");
            }
            MessageType::SystemStatusUpdate { status: _ } => {
                // This is typically sent from server to client, not client to server
                warn!("Received unexpected SystemStatusUpdate from client");
            }
            MessageType::StreamCreated { stream: _ } => {
                // This is typically sent from server to client, not client to server
                warn!("Received unexpected StreamCreated from client");
            }
            MessageType::StreamDeleted { stream_id: _ } => {
                // This is typically sent from server to client, not client to server
                warn!("Received unexpected StreamDeleted from client");
            }
            MessageType::StreamStarted { stream_id: _ } => {
                // This is typically sent from server to client, not client to server
                warn!("Received unexpected StreamStarted from client");
            }
            MessageType::StreamStopped { stream_id: _ } => {
                // This is typically sent from server to client, not client to server
                warn!("Received unexpected StreamStopped from client");
            }
            MessageType::Error { message } => {
                // This is typically sent from server to client, not client to server
                warn!("Received unexpected Error from client: {}", message);
            }
        }
    } else if msg.is_close() {
        debug!("Client {} sent close message", connection_id);
    }

    Ok(())
}

// Helper function to create WebSocket messages
pub fn create_stream_status_message(stream_id: String, status: StreamStatus) -> WebSocketMessage {
    WebSocketMessage {
        message_type: MessageType::StreamStatusUpdate { stream_id, status },
        data: serde_json::Value::Null,
        timestamp: chrono::Utc::now(),
    }
}

pub fn create_system_status_message(status: SystemStatus) -> WebSocketMessage {
    WebSocketMessage {
        message_type: MessageType::SystemStatusUpdate { status },
        data: serde_json::Value::Null,
        timestamp: chrono::Utc::now(),
    }
}

pub fn create_stream_created_message(stream: crate::models::StreamResponse) -> WebSocketMessage {
    WebSocketMessage {
        message_type: MessageType::StreamCreated { stream },
        data: serde_json::Value::Null,
        timestamp: chrono::Utc::now(),
    }
}

pub fn create_stream_deleted_message(stream_id: String) -> WebSocketMessage {
    WebSocketMessage {
        message_type: MessageType::StreamDeleted { stream_id },
        data: serde_json::Value::Null,
        timestamp: chrono::Utc::now(),
    }
}

pub fn create_stream_started_message(stream_id: String) -> WebSocketMessage {
    WebSocketMessage {
        message_type: MessageType::StreamStarted { stream_id },
        data: serde_json::Value::Null,
        timestamp: chrono::Utc::now(),
    }
}

pub fn create_stream_stopped_message(stream_id: String) -> WebSocketMessage {
    WebSocketMessage {
        message_type: MessageType::StreamStopped { stream_id },
        data: serde_json::Value::Null,
        timestamp: chrono::Utc::now(),
    }
}

pub fn create_error_message(message: String) -> WebSocketMessage {
    WebSocketMessage {
        message_type: MessageType::Error { message },
        data: serde_json::Value::Null,
        timestamp: chrono::Utc::now(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{StreamStatus};

    #[test]
    fn test_create_websocket_messages() {
        let stream_id = "test-stream".to_string();
        let status = StreamStatus::new(stream_id.clone());
        
        let message = create_stream_status_message(stream_id.clone(), status);
        match message.message_type {
            MessageType::StreamStatusUpdate { stream_id: msg_stream_id, status: _ } => {
                assert_eq!(msg_stream_id, stream_id);
            }
            _ => panic!("Expected StreamStatusUpdate message"),
        }
    }

    #[tokio::test]
    async fn test_connection_manager() {
        let manager = ConnectionManager::new();
        
        assert_eq!(manager.get_connection_count().await, 0);
        
        let (tx, _rx) = mpsc::unbounded_channel();
        manager.add_connection("test".to_string(), tx).await;
        
        assert_eq!(manager.get_connection_count().await, 1);
        
        manager.remove_connection("test").await;
        assert_eq!(manager.get_connection_count().await, 0);
    }
}
