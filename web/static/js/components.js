// UI Components for RTSP Stream Tool

// Modal management class - consolidated definition

// Stream Card Component
class StreamCard {
    constructor(streamData) {
        // 统一处理状态数据格式
        this.stream = {
            ...streamData,
            status: streamData.status || streamData.data?.status || {}
        };
        console.log('🃏 StreamCard created with:', this.stream); // 调试日志
        this.element = this.createElement();
        // 移除setupEventListeners调用，改为使用事件委托和EventBus
    }

    createElement() {
        // Handle both formats: direct fields or nested config
        const streamId = this.stream.config?.id || this.stream.id;
        const streamName = this.stream.config?.name || this.stream.name;
        const videoPath = this.stream.config?.video_path || this.stream.video_path;
        const rtspUrl = this.stream.config?.rtsp_url || this.stream.rtsp_url;
        const codec = this.stream.config?.codec || this.stream.codec;
        const bitrate = this.stream.config?.bitrate || this.stream.bitrate;
        
        const isRunning = this.stream.status?.is_running || 
                        this.stream.data?.is_running || 
                        false;
        const card = document.createElement('div');
        card.className = `stream-card ${isRunning ? 'running' : 'stopped'}`;
        card.dataset.streamId = streamId;

        // 使用data-action属性代替onclick，统一使用EventBus处理
        card.innerHTML = `
            <div class="stream-header">
                <h3 class="stream-title">${this.escapeHtml(streamName)}</h3>
                <span class="stream-status ${isRunning ? 'status-running' : 'status-stopped'}">
                    ${isRunning ? '运行中' : '已停止'}
                </span>
            </div>
            <div class="stream-info">
                <div class="stream-info-item">
                    <span class="stream-info-label">视频文件:</span>
                    <span class="stream-info-value" title="${this.escapeHtml(videoPath)}">
                        ${this.escapeHtml(extractFileName(videoPath))}
                    </span>
                </div>
                <div class="stream-info-item">
                    <span class="stream-info-label">RTSP地址:</span>
                    <span class="stream-info-value">${this.escapeHtml(rtspUrl)}</span>
                </div>
                <div class="stream-info-item">
                    <span class="stream-info-label">编码格式:</span>
                    <span class="stream-info-value">${this.escapeHtml(codec || 'copy')}</span>
                </div>
                <div class="stream-info-item">
                    <span class="stream-info-label">比特率:</span>
                    <span class="stream-info-value">${bitrate ? formatBitrate(bitrate) : '默认'}</span>
                </div>
            </div>
            <div class="stream-actions">
                <div class="stream-actions-left">
                    <button class="btn btn-sm ${isRunning ? 'btn-danger' : 'btn-success'}" 
                            data-action="toggle-stream" data-stream-id="${streamId}">
                        <i class="fas ${isRunning ? 'fa-stop' : 'fa-play'}"></i>
                        ${isRunning ? '停止' : '启动'}
                    </button>
                    <button class="btn btn-sm btn-outline" data-action="restart-stream" data-stream-id="${streamId}">
                        <i class="fas fa-redo"></i>
                        重启
                    </button>
                </div>
                <div class="stream-actions-right">
                    <button class="btn btn-sm btn-outline" data-action="preview-video" 
                            data-video-path="${videoPath}" title="预览视频">
                        <i class="fas fa-eye"></i>
                    </button>
                    <button class="btn btn-sm btn-outline" data-action="edit-stream" 
                            data-stream-id="${streamId}" title="编辑推流">
                        <i class="fas fa-edit"></i>
                    </button>
                    <button class="btn btn-sm btn-danger" data-action="delete-stream" 
                            data-stream-id="${streamId}" title="删除推流">
                        <i class="fas fa-trash"></i>
                    </button>
                </div>
            </div>
            ${isRunning ? this.createProgressSection() : ''}
        `;

        return card;
    }

    createProgressSection() {
        return `
            <div class="stream-progress">
                <div class="progress-bar">
                    <div class="progress-fill" style="width: 0%"></div>
                </div>
                <div class="stream-stats">
                    <span class="stat-fps">0.0 fps</span>
                    <span class="stat-bitrate">0 kbps</span>
                    <span class="stat-time">00:00</span>
                </div>
            </div>
        `;
    }

    updateStatus(status) {
        const card = this.element;
        const statusBadge = card.querySelector('.stream-status');
        const progressSection = card.querySelector('.stream-progress');
        
        // Update status badge
        if (status.is_running) {
            statusBadge.textContent = '运行中';
            statusBadge.className = 'stream-status status-running';
            card.classList.add('running');
            card.classList.remove('stopped');
            
            // Add progress section if not exists
            if (!progressSection) {
                const actionsDiv = card.querySelector('.stream-actions');
                actionsDiv.insertAdjacentHTML('beforebegin', this.createProgressSection());
            }
        } else {
            statusBadge.textContent = '已停止';
            statusBadge.className = 'stream-status status-stopped';
            card.classList.remove('running');
            card.classList.add('stopped');
            
            // Remove progress section
            if (progressSection) {
                progressSection.remove();
            }
        }

        // Update progress if running
        if (status.is_running) {
            this.updateProgress(status);
        }
    }

    updateProgress(status) {
        const card = this.element;
        const progressBar = card.querySelector('.progress-fill');
        const fpsElement = card.querySelector('.stat-fps');
        const bitrateElement = card.querySelector('.stat-bitrate');
        const timeElement = card.querySelector('.stat-time');
        
        if (progressBar && status.current_time && status.duration) {
            const progress = (status.current_time / status.duration) * 100;
            progressBar.style.width = `${Math.min(progress, 100)}%`;
        }
        
        if (fpsElement) fpsElement.textContent = status.fps.toFixed(1);
        if (bitrateElement) bitrateElement.textContent = formatBitrate(status.bitrate);
        if (timeElement) timeElement.textContent = formatDuration(status.current_time);
    }

    escapeHtml(text) {
        const div = document.createElement('div');
        div.textContent = text;
        return div.innerHTML;
    }
}

// Form validation and handling
class FormManager {
    constructor() {
        this.initializeForms();
    }

    initializeForms() {
        // Add Stream Form
        const addStreamForm = document.getElementById('add-stream-form');
        if (addStreamForm) {
            addStreamForm.addEventListener('submit', (e) => {
                e.preventDefault();
                this.handleAddStreamForm(e.target);
            });
        }

        // Settings Form
        const settingsForm = document.getElementById('settings-form');
        if (settingsForm) {
            settingsForm.addEventListener('submit', (e) => {
                e.preventDefault();
                this.handleSettingsForm(e.target);
            });
        }

        // Browse video button
        const browseBtn = document.getElementById('browse-video-btn');
        if (browseBtn) {
            browseBtn.addEventListener('click', () => {
                this.browseVideoFile();
            });
        }
    }

    handleAddStreamForm(form) {
        const formData = new FormData(form);
        const streamData = {
            name: formData.get('name'),
            video_path: formData.get('video_path'),
            rtsp_url: formData.get('rtsp_url'),
            codec: formData.get('codec') || null,
            bitrate: formData.get('bitrate') ? parseInt(formData.get('bitrate')) : null,
            resolution: formData.get('resolution') || null,
            loop_count: formData.get('loop_count') ? parseInt(formData.get('loop_count')) : null
        };

        // Validate form
        const errors = validateStreamForm(streamData);
        if (errors.length > 0) {
            showToast(errors.join('\n'), 'error');
            return;
        }

        // Create stream
        createStream(streamData)
            .then(() => {
                modalManager.close('add-stream-modal');
                form.reset();
                loadStreamsAndRender();
            })
            .catch(error => {
                console.error('Failed to create stream:', error);
            });
    }

    handleSettingsForm(form) {
        const formData = new FormData(form);
        const settings = {
            ffmpeg_path: formData.get('ffmpeg_path'),
            mediakit_enabled: formData.get('mediakit_enabled') === 'on',
            mediakit_rtsp_port: parseInt(formData.get('mediakit_rtsp_port')),
            mediakit_http_port: parseInt(formData.get('mediakit_http_port'))
        };

        // Save settings (this would typically be sent to the server)
        console.log('Saving settings:', settings);
        
        // For now, just show success message
        showToast('设置已保存', 'success');
        modalManager.close('settings-modal');
    }

    browseVideoFile() {
        // Create file input element
        const input = document.createElement('input');
        input.type = 'file';
        input.accept = 'video/*';
        
        input.addEventListener('change', (e) => {
            const file = e.target.files[0];
            if (file) {
                const videoPathInput = document.getElementById('video-path');
                
                // For web browsers, we can't access the full file path due to security restrictions
                // We'll use the file name and handle the upload/processing differently
                const fileName = file.name;
                videoPathInput.value = fileName;
                
                // Show file info
                showToast(`已选择文件: ${fileName}`, 'success');
                
                // Load video metadata (this will need server-side file handling)
                this.loadVideoMetadata(fileName);
            }
        });
        
        input.click();
    }

    async loadVideoMetadata(videoPath) {
        try {
            const metadata = await getVideoMetadata(videoPath);
            console.log('Video metadata:', metadata);
            
            // Auto-fill form fields based on metadata
            if (metadata.duration) {
                // Could set default loop count based on duration
            }
            
            showToast('视频元数据已加载', 'success');
        } catch (error) {
            console.error('Failed to load video metadata:', error);
        }
    }
}

// Stream management functions
async function loadStreamsAndRender() {
    try {
        const response = await loadStreams();
        renderStreams(response.data);
        updateActiveStreamsCount();
    } catch (error) {
        console.error('Failed to load streams:', error);
    }
}

async function renderStreams(streams) {
    const container = document.getElementById('streams-grid');
    if (!container) return;

    container.innerHTML = '';
    console.log('🎨 Rendering streams:', streams); // 调试日志

    if (streams.length === 0) {
        container.innerHTML = `
            <div class="empty-state">
                <i class="fas fa-video-slash"></i>
                <h3>暂无推流</h3>
                <p>点击"添加推流"按钮创建第一个推流任务</p>
            </div>
        `;
        return;
    }

    // 使用 for...of 循环替代 forEach 以便使用 await
    for (const streamData of streams) {
        // 确保每个流数据都有 status 字段
        // 首先获取流的最新状态
        let streamStatus = streamData.status;
        if (!streamStatus) {
            try {
                const statusResponse = await getStreamStatus(streamData.id);
                streamStatus = statusResponse.data;
            } catch (error) {
                console.error('Failed to get stream status:', error);
                streamStatus = {
                    is_running: false,
                    id: streamData.id,
                    start_time: null,
                    duration: null,
                    fps: 0,
                    bitrate: 0,
                    frames_encoded: 0,
                    current_time: 0,
                    speed: 0,
                    error: null,
                    last_update: null
                };
            }
        }
        
        const normalizedStream = {
            ...streamData,
            status: streamStatus
        };
        console.log('?? Normalized stream data:', normalizedStream); // 调试日志
        const card = new StreamCard(normalizedStream);
        container.appendChild(card.element);
    }
}

// StreamCard组件的事件处理 - 使用EventBus统一处理
// StreamCard内部的按钮现在使用data-action属性，通过app.js中的事件委托统一处理
// 不再需要单独的全局函数

// 保留兼容性函数，用于处理旧代码
function toggleStream(streamId) {
    if (typeof eventBus !== 'undefined' && eventBus.emit) {
        eventBus.emit('stream:toggle', { streamId });
    } else {
        console.error('EventBus not available for toggleStream');
    }
}

function restartStream(streamId) {
    if (typeof eventBus !== 'undefined' && eventBus.emit) {
        eventBus.emit('stream:restart', { streamId });
    } else {
        console.error('EventBus not available for restartStream');
    }
}

function previewVideo(videoPath) {
    if (typeof eventBus !== 'undefined' && eventBus.emit) {
        eventBus.emit('video:preview', { videoPath });
    } else {
        console.error('EventBus not available for previewVideo');
    }
}

function editStream(streamId) {
    if (typeof eventBus !== 'undefined' && eventBus.emit) {
        eventBus.emit('stream:edit', { streamId });
    } else {
        console.error('EventBus is not available for edit stream');
        showToast('编辑功能初始化失败，请刷新页面', 'error');
    }
}

// 确保browseVideoFile函数在全局可用
window.browseVideoFile = function() {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = 'video/*';
    
    input.addEventListener('change', (e) => {
        const file = e.target.files[0];
        if (file) {
            // 找到当前表单中的视频路径输入框
            let videoPathInput = document.querySelector('#edit-stream-form input[name="video_path"]');
            if (!videoPathInput) {
                videoPathInput = document.querySelector('#add-stream-form input[name="video_path"]');
            }
            
            if (videoPathInput) {
                // 浏览器安全限制，只能显示文件名
                videoPathInput.value = file.name;
                showToast(`已选择文件: ${file.name}`, 'success');
            }
        }
    });
    
    input.click();
}

function validateStreamForm(streamData) {
    const errors = [];

    if (!streamData.name) {
        errors.push('请填写推流名称');
    }
    if (!streamData.video_path) {
        errors.push('请填写视频文件路径');
    }
    if (!streamData.rtsp_url) {
        errors.push('请填写RTSP地址');
    }
    if (streamData.rtsp_url && !streamData.rtsp_url.startsWith('rtsp://')) {
        errors.push('RTSP地址必须以 rtsp:// 开头');
    }
    if (streamData.bitrate && streamData.bitrate < 100) {
        errors.push('比特率不能小于100kbps');
    }
    if (streamData.resolution && !/^\d+x\d+$/.test(streamData.resolution)) {
        errors.push('分辨率格式应为 宽x高 (如: 1920x1080)');
    }

    return errors;
}

function deleteStreamConfirm(streamId) {
    if (confirm('确定要删除这个推流吗？此操作不可撤销。')) {
        deleteStream(streamId)
            .then(() => {
                loadStreamsAndRender();
            })
            .catch(error => {
                console.error('Failed to delete stream:', error);
            });
    }
}

// System status functions
async function updateSystemStatus() {
    try {
        const response = await loadSystemStatus();
        updateSystemStatusDisplay(response.data);
    } catch (error) {
        console.error('Failed to update system status:', error);
    }
}

// Utility functions
function updateActiveStreamsCount() {
    const cards = document.querySelectorAll('.stream-card.running');
    const count = cards.length;
    
    const activeStreamsElement = document.getElementById('active-streams');
    if (activeStreamsElement) {
        activeStreamsElement.textContent = count;
    }
}

// 不再定义重复的ModalManager，使用app.js中的统一版本

// 等待app.js初始化完成后再进行DOM操作
document.addEventListener('DOMContentLoaded', () => {
    // 等待主应用初始化完成
    const checkAppInitialization = () => {
        if (typeof window.app !== 'undefined' && window.app.modalManager) {
            // 应用已初始化，设置组件的事件监听器
            
            // 移除重复的按钮事件监听器设置，这些按钮现在通过app.js中的全局事件委托处理
            // 只需确保按钮有正确的data-action属性即可
            
            // 为全局按钮添加data-action属性，让事件委托能捕获到
            const addStreamBtn = document.getElementById('add-stream-btn');
            if (addStreamBtn && !addStreamBtn.hasAttribute('data-action')) {
                addStreamBtn.setAttribute('data-action', 'add-stream');
            }

            const settingsBtn = document.getElementById('settings-btn');
            if (settingsBtn && !settingsBtn.hasAttribute('data-action')) {
                settingsBtn.setAttribute('data-action', 'open-settings');
            }

            const refreshBtn = document.getElementById('refresh-btn');
            if (refreshBtn && !refreshBtn.hasAttribute('data-action')) {
                refreshBtn.setAttribute('data-action', 'refresh');
            }

            const batchStartBtn = document.getElementById('batch-start-btn');
            if (batchStartBtn && !batchStartBtn.hasAttribute('data-action')) {
                batchStartBtn.setAttribute('data-action', 'batch-start');
            }

            const batchStopBtn = document.getElementById('batch-stop-btn');
            if (batchStopBtn && !batchStopBtn.hasAttribute('data-action')) {
                batchStopBtn.setAttribute('data-action', 'batch-stop');
            }

            // 如果应用已经初始化完成，初始化完成后会自动加载数据
            // 如果应用没有自动加载数据，可以通过设置定时器检查
            setTimeout(() => {
                if (window.app && typeof window.app.loadInitialData === 'function') {
                    window.app.loadInitialData();
                }
            }, 500);
            
            console.log('🔧 Components.js initialized with app');
        } else {
            // 应用尚未初始化，等待一段时间后重试
            console.log('⏳ Waiting for app initialization...');
            setTimeout(checkAppInitialization, 100);
        }
    };

    // 开始检查应用初始化状态
    checkAppInitialization();
});

// Batch operations
async function batchStreamOperation(operation) {
    const cards = document.querySelectorAll('.stream-card');
    const streamIds = Array.from(cards).map(card => card.dataset.streamId);
    
    if (streamIds.length === 0) {
        showToast('没有可操作的推流', 'warning');
        return;
    }

    showLoadingSpinner();
    
    try {
        const promises = streamIds.map(streamId => {
            if (operation === 'start') {
                return startStream(streamId);
            } else {
                return stopStream(streamId);
            }
        });

        await Promise.allSettled(promises);
        showToast(`批量${operation === 'start' ? '启动' : '停止'}操作完成`, 'success');
        
        // Refresh streams
        setTimeout(loadStreamsAndRender, 1000);
    } catch (error) {
        console.error('Batch operation failed:', error);
        showToast('批量操作失败', 'error');
    } finally {
        hideLoadingSpinner();
    }
}

// Export functions for global access
window.toggleStream = toggleStream;
window.restartStream = restartStream;
window.previewVideo = previewVideo;
window.editStream = editStream;
window.deleteStreamConfirm = deleteStreamConfirm;
window.loadStreamsAndRender = loadStreamsAndRender;
window.updateSystemStatus = updateSystemStatus;
window.batchStreamOperation = batchStreamOperation;
