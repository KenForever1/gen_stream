// API Client for RTSP Stream Tool
class ApiClient {
    constructor(baseUrl = '') {
        this.baseUrl = baseUrl;
    }

    async request(endpoint, options = {}) {
        const url = `${this.baseUrl}/api${endpoint}`;
        const config = {
            headers: {
                'Content-Type': 'application/json',
                ...options.headers
            },
            ...options
        };

        try {
            const response = await fetch(url, config);
            const data = await response.json();

            if (!response.ok) {
                throw new Error(data.error || `HTTP error! status: ${response.status}`);
            }

            return data;
        } catch (error) {
            console.error('API request failed:', error);
            throw error;
        }
    }

    // Stream Management
    async getStreams() {
        return this.request('/streams');
    }

    async getStream(streamId) {
        return this.request(`/streams/${streamId}`);
    }

    async createStream(streamData) {
        return this.request('/streams', {
            method: 'POST',
            body: JSON.stringify(streamData)
        });
    }

    async updateStream(streamId, streamData) {
        return this.request(`/streams/${streamId}`, {
            method: 'PUT',
            body: JSON.stringify(streamData)
        });
    }

    async deleteStream(streamId) {
        return this.request(`/streams/${streamId}`, {
            method: 'DELETE'
        });
    }

    // Stream Control
    async startStream(streamId) {
        return this.request(`/streams/${streamId}/start`, {
            method: 'POST'
        });
    }

    async stopStream(streamId) {
        return this.request(`/streams/${streamId}/stop`, {
            method: 'POST'
        });
    }

    async restartStream(streamId) {
        return this.request(`/streams/${streamId}/restart`, {
            method: 'POST'
        });
    }

    async getStreamStatus(streamId) {
        return this.request(`/streams/${streamId}/status`);
    }

    async getStreamLogs(streamId) {
        return this.request(`/streams/${streamId}/logs`);
    }

    // System Information
    async getSystemStatus() {
        return this.request('/system/status');
    }

    async getVideoMetadata(videoPath) {
        const params = new URLSearchParams({ path: videoPath });
        return this.request(`/videos/metadata?${params}`);
    }

    // Health Check
    async healthCheck() {
        return this.request('/health');
    }
}

// Create global API client instance
const api = new ApiClient();

// Utility functions for API calls
async function handleApiCall(apiCall, showLoading = true) {
    if (showLoading) {
        showLoadingSpinner();
    }

    try {
        const result = await apiCall();
        return result;
    } catch (error) {
        console.error('API call failed:', error);
        showToast(error.message || '操作失败', 'error');
        throw error;
    } finally {
        if (showLoading) {
            hideLoadingSpinner();
        }
    }
}

// Stream management functions
async function loadStreams() {
    const response = await handleApiCall(() => api.getStreams());
    // 统一流数据格式，确保每个流都有 status 字段
    console.log('📡 Raw streams response:', response); // 调试日志
    if (response.data && Array.isArray(response.data)) {
        const normalizedStreams = response.data.map(stream => {
            return {
                ...stream,
                status: stream.status || {
                    is_running: stream.is_running || false,
                    id: stream.id,
                    start_time: stream.start_time,
                    duration: stream.duration,
                    fps: stream.fps,
                    bitrate: stream.bitrate,
                    frames_encoded: stream.frames_encoded,
                    current_time: stream.current_time,
                    speed: stream.speed,
                    error: stream.error,
                    last_update: stream.last_update
                }
            };
        });
        console.log('🔄 Normalized streams:', normalizedStreams); // 调试日志
        return {
            ...response,
            data: normalizedStreams
        };
    }
    return response;
}

async function createStream(streamData) {
    return handleApiCall(() => api.createStream(streamData));
}

async function updateStream(streamId, streamData) {
    return handleApiCall(() => api.updateStream(streamId, streamData));
}

async function deleteStream(streamId) {
    return handleApiCall(() => api.deleteStream(streamId));
}

async function startStream(streamId) {
    return handleApiCall(() => api.startStream(streamId));
}

async function stopStream(streamId) {
    return handleApiCall(() => api.stopStream(streamId));
}

async function restartStream(streamId) {
    return handleApiCall(() => api.restartStream(streamId));
}

async function getStreamStatus(streamId) {
    const response = await handleApiCall(() => api.getStreamStatus(streamId), false);
    // 统一格式为 {is_running: bool, ...}
    console.log('📡 Raw API response:', response); // 调试日志
    return {
        ...response,
        data: {
            ...response.data,
            is_running: response.data?.is_running,
            id: response.data?.id || streamId
        }
    };
}

// System functions
async function loadSystemStatus() {
    return handleApiCall(() => api.getSystemStatus(), false);
}

async function getVideoMetadata(videoPath) {
    return handleApiCall(() => api.getVideoMetadata(videoPath));
}

// Utility functions for UI
function showLoadingSpinner() {
    document.getElementById('loading').classList.add('show');
}

function hideLoadingSpinner() {
    document.getElementById('loading').classList.remove('show');
}

function showToast(message, type = 'info') {
    const container = document.getElementById('toast-container');
    const toast = document.createElement('div');
    toast.className = `toast ${type}`;
    toast.textContent = message;
    
    container.appendChild(toast);
    
    // Auto remove after 3 seconds
    setTimeout(() => {
        if (toast.parentNode) {
            toast.parentNode.removeChild(toast);
        }
    }, 3000);
}

// Format functions
function formatFileSize(bytes) {
    if (bytes === 0) return '0 Bytes';
    
    const k = 1024;
    const sizes = ['Bytes', 'KB', 'MB', 'GB', 'TB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    
    return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
}

function formatDuration(seconds) {
    const hours = Math.floor(seconds / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    const secs = Math.floor(seconds % 60);
    
    if (hours > 0) {
        return `${hours}:${minutes.toString().padStart(2, '0')}:${secs.toString().padStart(2, '0')}`;
    } else {
        return `${minutes}:${secs.toString().padStart(2, '0')}`;
    }
}

function formatBitrate(bitrate) {
    if (bitrate >= 1000000) {
        return (bitrate / 1000000).toFixed(1) + ' Mbps';
    } else if (bitrate >= 1000) {
        return (bitrate / 1000).toFixed(1) + ' kbps';
    } else {
        return bitrate + ' bps';
    }
}

function formatPercentage(value) {
    return (value * 100).toFixed(1) + '%';
}

function formatDate(dateString) {
    const date = new Date(dateString);
    return date.toLocaleString('zh-CN');
}

// Validation functions
function validateStreamForm(formData) {
    const errors = [];
    
    if (!formData.name || formData.name.trim().length === 0) {
        errors.push('推流名称不能为空');
    }
    
    if (!formData.video_path || formData.video_path.trim().length === 0) {
        errors.push('视频文件路径不能为空');
    }
    
    if (!formData.rtsp_url || formData.rtsp_url.trim().length === 0) {
        errors.push('RTSP推流地址不能为空');
    }
    
    if (formData.rtsp_url && !formData.rtsp_url.startsWith('rtsp://')) {
        errors.push('RTSP地址必须以 rtsp:// 开头');
    }
    
    if (formData.bitrate && (formData.bitrate < 100 || formData.bitrate > 100000)) {
        errors.push('比特率必须在 100-100000 kbps 之间');
    }
    
    return errors;
}

// File handling
function formatVideoPath(path) {
    // Normalize path for display
    return path.replace(/^\/+/, '').replace(/\\+/g, '/');
}

function extractFileName(path) {
    return path.split('/').pop() || path.split('\\').pop() || path;
}

function getFileExtension(filename) {
    return filename.split('.').pop().toLowerCase();
}

function isVideoFile(filename) {
    const videoExtensions = ['mp4', 'avi', 'mov', 'mkv', 'wmv', 'flv', 'webm', 'm4v'];
    const extension = getFileExtension(filename);
    return videoExtensions.includes(extension);
}

// Export for use in other modules
window.ApiClient = ApiClient;
window.api = api;
window.handleApiCall = handleApiCall;
window.loadStreams = loadStreams;
window.createStream = createStream;
window.updateStream = updateStream;
window.deleteStream = deleteStream;
window.startStream = startStream;
window.stopStream = stopStream;
window.restartStream = restartStream;
window.getStreamStatus = getStreamStatus;
window.loadSystemStatus = loadSystemStatus;
window.getVideoMetadata = getVideoMetadata;
window.showLoadingSpinner = showLoadingSpinner;
window.hideLoadingSpinner = hideLoadingSpinner;
window.showToast = showToast;
window.formatFileSize = formatFileSize;
window.formatDuration = formatDuration;
window.formatBitrate = formatBitrate;
window.formatPercentage = formatPercentage;
window.formatDate = formatDate;
window.validateStreamForm = validateStreamForm;
window.formatVideoPath = formatVideoPath;
window.extractFileName = extractFileName;
window.getFileExtension = getFileExtension;
window.isVideoFile = isVideoFile;
