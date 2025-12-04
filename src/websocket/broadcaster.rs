use std::sync::Arc;
use tokio::sync::{RwLock, mpsc};
use warp::ws::Message;
use log::{debug, warn};
use std::collections::HashMap;

pub struct Broadcaster {
    clients: Arc<RwLock<HashMap<String, mpsc::UnboundedSender<Message>>>>,
    message_tx: mpsc::UnboundedSender<Message>,
}

impl Broadcaster {
    pub fn new() -> Self {
        let (message_tx, message_rx) = mpsc::unbounded_channel::<Message>();
        let clients = Arc::new(RwLock::new(HashMap::new()));
        
        let broadcaster = Self {
            clients: clients.clone(),
            message_tx,
        };

        // Start the broadcast task
        tokio::spawn(Self::broadcast_task(clients, message_rx));
        
        broadcaster
    }

    pub async fn broadcast(&self, message: Message) -> crate::error::Result<()> {
        self.message_tx.send(message)
            .map_err(|e| crate::error::AppError::StreamError(format!("Failed to broadcast message: {}", e)))?;
        Ok(())
    }

    pub async fn add_client(&self, id: String, sender: mpsc::UnboundedSender<Message>) {
        let mut clients = self.clients.write().await;
        clients.insert(id, sender);
        debug!("Added client to broadcaster. Total clients: {}", clients.len());
    }

    pub async fn remove_client(&self, id: &str) {
        let mut clients = self.clients.write().await;
        clients.remove(id);
        debug!("Removed client from broadcaster. Total clients: {}", clients.len());
    }

    pub async fn get_client_count(&self) -> usize {
        let clients = self.clients.read().await;
        clients.len()
    }

    async fn broadcast_task(
        clients: Arc<RwLock<HashMap<String, mpsc::UnboundedSender<Message>>>>,
        mut message_rx: mpsc::UnboundedReceiver<Message>,
    ) {
        while let Some(message) = message_rx.recv().await {
            let clients_read = clients.read().await;
            let mut disconnected_clients = Vec::new();

            for (client_id, sender) in clients_read.iter() {
                match sender.send(message.clone()) {
                    Ok(_) => {
                        debug!("Message sent to client: {}", client_id);
                    }
                    Err(_) => {
                        warn!("Failed to send message to client: {}, removing from list", client_id);
                        disconnected_clients.push(client_id.clone());
                    }
                }
            }

            // Remove disconnected clients
            if !disconnected_clients.is_empty() {
                drop(clients_read); // Release the read lock
                let mut clients_guard = clients.write().await;
                for client_id in disconnected_clients {
                    clients_guard.remove(&client_id);
                }
            }
        }

        debug!("Broadcast task ended");
    }
}

impl Default for Broadcaster {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    #[tokio::test]
    async fn test_broadcaster() {
        let broadcaster = Broadcaster::new();
        
        // Test initial state
        assert_eq!(broadcaster.get_client_count().await, 0);
        
        // Add a client
        let (tx, mut rx) = mpsc::unbounded_channel();
        broadcaster.add_client("test_client".to_string(), tx).await;
        
        assert_eq!(broadcaster.get_client_count().await, 1);
        
        // Broadcast a message
        let message = Message::text("test message");
        broadcaster.broadcast(message).await.unwrap();
        
        // Check if message was received
        let received = rx.recv().await.unwrap();
        assert_eq!(received.to_str().unwrap(), "test message");
        
        // Remove client
        broadcaster.remove_client("test_client").await;
        assert_eq!(broadcaster.get_client_count().await, 0);
    }

    #[tokio::test]
    async fn test_multiple_clients() {
        let broadcaster = Broadcaster::new();
        
        // Add multiple clients
        let (tx1, mut rx1) = mpsc::unbounded_channel();
        let (tx2, mut rx2) = mpsc::unbounded_channel();
        
        broadcaster.add_client("client1".to_string(), tx1).await;
        broadcaster.add_client("client2".to_string(), tx2).await;
        
        assert_eq!(broadcaster.get_client_count().await, 2);
        
        // Broadcast a message
        let message = Message::text("broadcast test");
        broadcaster.broadcast(message).await.unwrap();
        
        // Check if all clients received the message
        let received1 = rx1.recv().await.unwrap();
        let received2 = rx2.recv().await.unwrap();
        
        assert_eq!(received1.to_str().unwrap(), "broadcast test");
        assert_eq!(received2.to_str().unwrap(), "broadcast test");
        
        // Remove clients
        broadcaster.remove_client("client1").await;
        broadcaster.remove_client("client2").await;
        assert_eq!(broadcaster.get_client_count().await, 0);
    }

    #[tokio::test]
    async fn test_disconnected_client_cleanup() {
        let broadcaster = Broadcaster::new();
        
        // Add a client
        let (tx, _rx) = mpsc::unbounded_channel();
        broadcaster.add_client("test_client".to_string(), tx).await;
        
        assert_eq!(broadcaster.get_client_count().await, 1);
        
        // Drop the receiver to simulate disconnection
        drop(_rx);
        
        // Try to send a message, which should fail and clean up the client
        let message = Message::text("test message");
        broadcaster.broadcast(message).await.unwrap();
        
        // Give some time for the cleanup to happen
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        
        // The client should be removed
        assert_eq!(broadcaster.get_client_count().await, 0);
    }
}
