// WebSocket Client for RTSP Stream Tool
class WebSocketClient {
    constructor() {
        this.ws = null;
        this.reconnectAttempts = 0;
        this.maxReconnectAttempts = 5;
        this.reconnectInterval = 5000;
        this.isConnected = false;
        this.messageHandlers = new Map();
        this.onConnectCallback = null;
        this.onDisconnectCallback = null;
        this.onErrorCallback = null;
    }

    connect(url) {
        if (this.ws && this.ws.readyState === WebSocket.OPEN) {
            console.log('WebSocket already connected');
            return;
        }

        console.log('Connecting to WebSocket:', url);
        
        try {
            this.ws = new WebSocket(url);
            this.setupEventHandlers();
        } catch (error) {
            console.error('Failed to create WebSocket connection:', error);
            this.handleConnectionError(error);
        }
    }

    setupEventHandlers() {
        this.ws.onopen = (event) => {
            console.log('WebSocket connected:', event);
            this.isConnected = true;
            this.reconnectAttempts = 0;
            
            if (this.onConnectCallback) {
                this.onConnectCallback(event);
            }
        };

        this.ws.onmessage = (event) => {
            try {
                const message = JSON.parse(event.data);
                this.handleMessage(message);
            } catch (error) {
                console.error('Failed to parse WebSocket message:', error, event.data);
            }
        };

        this.ws.onclose = (event) => {
            console.log('WebSocket disconnected:', event);
            this.isConnected = false;
            
            if (this.onDisconnectCallback) {
                this.onDisconnectCallback(event);
            }

            // Attempt to reconnect if not intentionally closed
            if (!event.wasClean && this.reconnectAttempts < this.maxReconnectAttempts) {
                this.attemptReconnect();
            }
        };

        this.ws.onerror = (event) => {
            console.error('WebSocket error:', event);
            this.handleConnectionError(event);
        };
    }

    handleMessage(message) {
        const { message_type, data, timestamp } = message;
        
        console.log('WebSocket message received:', { message_type, data, timestamp });

        // Call specific message handlers
        if (this.messageHandlers.has(message_type.type)) {
            const handler = this.messageHandlers.get(message_type.type);
            try {
                handler(message);
            } catch (error) {
                console.error('Error in message handler:', error);
            }
        }

        // Handle different message types
        switch (message_type.type) {
            case 'StreamStatusUpdate':
                this.handleStreamStatusUpdate(message_type.stream_id, message_type.status);
                break;
            case 'SystemStatusUpdate':
                this.handleSystemStatusUpdate(message_type.status);
                break;
            case 'StreamCreated':
                this.handleStreamCreated(message_type.stream);
                break;
            case 'StreamDeleted':
                this.handleStreamDeleted(message_type.stream_id);
                break;
            case 'StreamStarted':
                this.handleStreamStarted(message_type.stream_id);
                break;
            case 'StreamStopped':
                this.handleStreamStopped(message_type.stream_id);
                break;
            case 'Error':
                this.handleError(message_type.message);
                break;
        }
    }

    handleStreamStatusUpdate(streamId, status) {
        console.log('Stream status updated:', { streamId, status });
        
        // Update stream card in UI
        updateStreamCard(streamId, status);
        
        // Update active streams count
        updateActiveStreamsCount();
        
        // Show notification for important status changes
        if (status.error) {
            showToast(`推流 ${streamId} 发生错误: ${status.error}`, 'error');
        }
    }

    handleSystemStatusUpdate(systemStatus) {
        console.log('System status updated:', systemStatus);
        
        // Update system status display
        updateSystemStatusDisplay(systemStatus);
    }

    handleStreamCreated(stream) {
        console.log('Stream created:', stream);
        
        // Refresh streams list
        if (typeof loadStreamsAndRender === 'function') {
            loadStreamsAndRender();
        }
        
        showToast(`推流 ${stream.config.name} 已创建`, 'success');
    }

    handleStreamDeleted(streamId) {
        console.log('Stream deleted:', streamId);
        
        // Remove stream card from UI
        removeStreamCard(streamId);
        
        // Update active streams count
        updateActiveStreamsCount();
        
        showToast(`推流 ${streamId} 已删除`, 'info');
    }

    handleStreamStarted(streamId) {
        console.log('Stream started:', streamId);
        
        // Update stream card
        const card = document.querySelector(`[data-stream-id="${streamId}"]`);
        if (card) {
            card.classList.add('running');
            card.classList.remove('stopped');
            
            const statusBadge = card.querySelector('.stream-status');
            if (statusBadge) {
                statusBadge.textContent = '运行中';
                statusBadge.className = 'stream-status status-running';
            }
        }
        
        showToast(`推流 ${streamId} 已启动`, 'success');
    }

    handleStreamStopped(streamId) {
        console.log('Stream stopped:', streamId);
        
        // Update stream card
        const card = document.querySelector(`[data-stream-id="${streamId}"]`);
        if (card) {
            card.classList.remove('running');
            card.classList.add('stopped');
            
            const statusBadge = card.querySelector('.stream-status');
            if (statusBadge) {
                statusBadge.textContent = '已停止';
                statusBadge.className = 'stream-status status-stopped';
            }
        }
        
        showToast(`推流 ${streamId} 已停止`, 'info');
    }

    handleError(message) {
        console.error('Server error:', message);
        showToast(message, 'error');
    }

    handleConnectionError(error) {
        console.error('WebSocket connection error:', error);
        
        if (this.onErrorCallback) {
            this.onErrorCallback(error);
        }
        
        showToast('WebSocket连接失败', 'error');
    }

    attemptReconnect() {
        this.reconnectAttempts++;
        console.log(`Attempting to reconnect (${this.reconnectAttempts}/${this.maxReconnectAttempts})...`);
        
        setTimeout(() => {
            const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
            const wsUrl = `${protocol}//${window.location.host}/ws`;
            this.connect(wsUrl);
        }, this.reconnectInterval);
    }

    disconnect() {
        if (this.ws) {
            this.ws.close();
            this.ws = null;
        }
        this.isConnected = false;
    }

    send(message) {
        if (this.ws && this.ws.readyState === WebSocket.OPEN) {
            this.ws.send(JSON.stringify(message));
        } else {
            console.warn('WebSocket not connected, cannot send message:', message);
        }
    }

    // Event handler registration
    onConnect(callback) {
        this.onConnectCallback = callback;
    }

    onDisconnect(callback) {
        this.onDisconnectCallback = callback;
    }

    onError(callback) {
        this.onErrorCallback = callback;
    }

    onMessage(messageType, handler) {
        this.messageHandlers.set(messageType, handler);
    }

    // Utility methods
    getConnectionState() {
        if (!this.ws) return 'DISCONNECTED';
        
        switch (this.ws.readyState) {
            case WebSocket.CONNECTING: return 'CONNECTING';
            case WebSocket.OPEN: return 'OPEN';
            case WebSocket.CLOSING: return 'CLOSING';
            case WebSocket.CLOSED: return 'CLOSED';
            default: return 'UNKNOWN';
        }
    }

    isReady() {
        return this.isConnected && this.ws && this.ws.readyState === WebSocket.OPEN;
    }
}

// Create global WebSocket client instance
const wsClient = new WebSocketClient();

// Initialize WebSocket connection
function initializeWebSocket() {
    const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    const wsUrl = `${protocol}//${window.location.host}/ws`;
    
    wsClient.connect(wsUrl);
}

// UI update functions
function updateStreamCard(streamId, status) {
    const card = document.querySelector(`[data-stream-id="${streamId}"]`);
    if (!card) return;

    // Update status badge
    const statusBadge = card.querySelector('.stream-status');
    if (statusBadge) {
        if (status.is_running) {
            statusBadge.textContent = '运行中';
            statusBadge.className = 'stream-status status-running';
            card.classList.add('running');
            card.classList.remove('stopped');
        } else {
            statusBadge.textContent = '已停止';
            statusBadge.className = 'stream-status status-stopped';
            card.classList.remove('running');
            card.classList.add('stopped');
        }
    }

    // Update progress bar
    const progressBar = card.querySelector('.progress-fill');
    if (progressBar && status.current_time && status.duration) {
        const progress = (status.current_time / status.duration) * 100;
        progressBar.style.width = `${progress}%`;
    }

    // Update stats
    const fpsElement = card.querySelector('.stat-fps');
    const bitrateElement = card.querySelector('.stat-bitrate');
    const timeElement = card.querySelector('.stat-time');
    
    if (fpsElement) fpsElement.textContent = status.fps.toFixed(1);
    if (bitrateElement) bitrateElement.textContent = formatBitrate(status.bitrate);
    if (timeElement) timeElement.textContent = formatDuration(status.current_time);
}

function updateSystemStatusDisplay(systemStatus) {
    // Update MediaKit status
    const mediakitStatus = document.getElementById('mediakit-status');
    if (mediakitStatus) {
        const status = systemStatus.mediakit_status;
        if (status === 'Running') {
            mediakitStatus.textContent = '运行中';
            mediakitStatus.className = 'status-badge status-running';
        } else if (status === 'Stopped') {
            mediakitStatus.textContent = '已停止';
            mediakitStatus.className = 'status-badge status-stopped';
        } else {
            mediakitStatus.textContent = '未知';
            mediakitStatus.className = 'status-badge status-unknown';
        }
    }

    // Update active streams count
    const activeStreamsElement = document.getElementById('active-streams');
    if (activeStreamsElement) {
        activeStreamsElement.textContent = systemStatus.active_streams;
    }

    // Update CPU usage
    const cpuUsageElement = document.getElementById('cpu-usage');
    if (cpuUsageElement) {
        cpuUsageElement.textContent = formatPercentage(systemStatus.cpu_usage / 100);
    }

    // Update memory usage
    const memoryUsageElement = document.getElementById('memory-usage');
    if (memoryUsageElement) {
        const memoryPercentage = systemStatus.total_memory > 0 
            ? systemStatus.memory_usage / systemStatus.total_memory 
            : 0;
        memoryUsageElement.textContent = formatPercentage(memoryPercentage);
    }
}

function updateActiveStreamsCount() {
    // This would typically be called when streams are added/removed
    // The actual count should be updated via WebSocket messages
}

function removeStreamCard(streamId) {
    const card = document.querySelector(`[data-stream-id="${streamId}"]`);
    if (card) {
        card.remove();
    }
}

// Auto-connect when page loads
document.addEventListener('DOMContentLoaded', () => {
    // Wait a bit before connecting to ensure the page is ready
    setTimeout(initializeWebSocket, 1000);
});

// Reconnect on page visibility change (when user returns to tab)
document.addEventListener('visibilitychange', () => {
    if (!document.hidden && !wsClient.isReady()) {
        console.log('Page became visible, reconnecting WebSocket');
        initializeWebSocket();
    }
});

// Export for use in other modules
window.WebSocketClient = WebSocketClient;
window.wsClient = wsClient;
window.initializeWebSocket = initializeWebSocket;
