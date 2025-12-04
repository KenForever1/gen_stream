/**
 * RTSP视频流推流工具 - 主应用
 * 采用模块化和事件驱动架构
 */

// 全局应用状态
const AppState = {
    streams: new Map(),
    systemStatus: null,
    isInitialized: false,
    updateIntervals: new Map()
};

// 事件总线 - 用于组件间通信
class EventBus {
    constructor() {
        this.events = new Map();
    }

    on(event, callback) {
        if (!this.events.has(event)) {
            this.events.set(event, []);
        }
        this.events.get(event).push(callback);
    }

    emit(event, data) {
        if (this.events.has(event)) {
            this.events.get(event).forEach(callback => callback(data));
        }
    }

    off(event, callback) {
        if (this.events.has(event)) {
            const callbacks = this.events.get(event);
            const index = callbacks.indexOf(callback);
            if (index > -1) {
                callbacks.splice(index, 1);
            }
        }
    }
}

const eventBus = new EventBus();

// 模态框管理器
class ModalManager {
    constructor() {
        this.modals = new Map();
        this.activeModal = null;
        this.init();
    }

    init() {
        document.querySelectorAll('.modal').forEach(modal => {
            const modalId = modal.dataset.modal || modal.id;
            this.modals.set(modalId, modal);
            
            // 设置关闭按钮
            modal.querySelectorAll('[data-action="close-modal"]').forEach(btn => {
                btn.addEventListener('click', () => this.close(modalId));
            });

            // 点击外部关闭
            modal.addEventListener('click', (e) => {
                if (e.target === modal) {
                    this.close(modalId);
                }
            });
        });
    }

    open(modalId) {
        const modal = this.modals.get(modalId);
        if (modal) {
            // 关闭当前打开的模态框
            if (this.activeModal && this.activeModal !== modalId) {
                this.close(this.activeModal);
            }
            
            modal.classList.add('show');
            document.body.style.overflow = 'hidden';
            this.activeModal = modalId;
            
            eventBus.emit('modal:opened', { modalId });
        } else {
            console.error(`Modal not found: ${modalId}`);
        }
    }

    close(modalId) {
        const modal = this.modals.get(modalId);
        if (modal) {
            modal.classList.remove('show');
            document.body.style.overflow = '';
            if (this.activeModal === modalId) {
                this.activeModal = null;
            }
            
            eventBus.emit('modal:closed', { modalId });
        }
    }

    closeAll() {
        this.modals.forEach((modal, modalId) => {
            this.close(modalId);
        });
    }

    isOpen(modalId) {
        const modal = this.modals.get(modalId);
        return modal && modal.classList.contains('show');
    }
}

// 流卡片组件
class StreamCard {
    constructor(streamData) {
        this.stream = this.normalizeStreamData(streamData);
        this.element = this.createElement();
        this.setupEventListeners();
    }

    normalizeStreamData(streamData) {
        return {
            id: streamData.id || streamData.config?.id,
            name: streamData.name || streamData.config?.name,
            video_path: streamData.video_path || streamData.config?.video_path,
            rtsp_url: streamData.rtsp_url || streamData.config?.rtsp_url,
            codec: streamData.codec || streamData.config?.codec || 'copy',
            bitrate: streamData.bitrate || streamData.config?.bitrate,
            resolution: streamData.resolution || streamData.config?.resolution,
            loop_count: streamData.loop_count || streamData.config?.loop_count,
            status: streamData.status || {
                is_running: false,
                fps: 0,
                bitrate: 0,
                current_time: 0,
                duration: 0
            }
        };
    }

    createElement() {
        const card = document.createElement('div');
        card.className = `stream-card ${this.stream.status.is_running ? 'running' : 'stopped'}`;
        card.dataset.streamId = this.stream.id;

        card.innerHTML = `
            <div class="stream-header">
                <h3 class="stream-title">${this.escapeHtml(this.stream.name)}</h3>
                <span class="stream-status ${this.stream.status.is_running ? 'status-running' : 'status-stopped'}">
                    ${this.stream.status.is_running ? '运行中' : '已停止'}
                </span>
            </div>
            <div class="stream-info">
                <div class="stream-info-item">
                    <span class="stream-info-label">视频文件:</span>
                    <span class="stream-info-value" title="${this.escapeHtml(this.stream.video_path)}">
                        ${this.escapeHtml(this.extractFileName(this.stream.video_path))}
                    </span>
                </div>
                <div class="stream-info-item">
                    <span class="stream-info-label">RTSP地址:</span>
                    <span class="stream-info-value">${this.escapeHtml(this.stream.rtsp_url)}</span>
                </div>
                <div class="stream-info-item">
                    <span class="stream-info-label">编码格式:</span>
                    <span class="stream-info-value">${this.escapeHtml(this.stream.codec)}</span>
                </div>
                <div class="stream-info-item">
                    <span class="stream-info-label">比特率:</span>
                    <span class="stream-info-value">${this.stream.bitrate ? this.formatBitrate(this.stream.bitrate) : '默认'}</span>
                </div>
            </div>
            <div class="stream-actions">
                <div class="stream-actions-left">
                    <button class="btn btn-sm ${this.stream.status.is_running ? 'btn-danger' : 'btn-success'}" 
                            data-action="toggle-stream" data-stream-id="${this.stream.id}">
                        <i class="fas ${this.stream.status.is_running ? 'fa-stop' : 'fa-play'}"></i>
                        ${this.stream.status.is_running ? '停止' : '启动'}
                    </button>
                    <button class="btn btn-sm btn-outline" data-action="restart-stream" data-stream-id="${this.stream.id}">
                        <i class="fas fa-redo"></i>
                        重启
                    </button>
                </div>
                <div class="stream-actions-right">
                    <button class="btn btn-sm btn-outline" data-action="preview-video" 
                            data-video-path="${this.stream.video_path}" title="预览视频">
                        <i class="fas fa-eye"></i>
                    </button>
                    <button class="btn btn-sm btn-outline" data-action="edit-stream" 
                            data-stream-id="${this.stream.id}" title="编辑推流">
                        <i class="fas fa-edit"></i>
                    </button>
                    <button class="btn btn-sm btn-danger" data-action="delete-stream" 
                            data-stream-id="${this.stream.id}" title="删除推流">
                        <i class="fas fa-trash"></i>
                    </button>
                </div>
            </div>
            ${this.stream.status.is_running ? this.createProgressSection() : ''}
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

    setupEventListeners() {
        // 使用事件委托处理所有按钮点击
        this.element.addEventListener('click', (e) => {
            const action = e.target.dataset.action;
            const streamId = e.target.dataset.streamId;
            const videoPath = e.target.dataset.videoPath;

            switch (action) {
                case 'toggle-stream':
                    eventBus.emit('stream:toggle', { streamId });
                    break;
                case 'restart-stream':
                    eventBus.emit('stream:restart', { streamId });
                    break;
                case 'preview-video':
                    eventBus.emit('video:preview', { videoPath });
                    break;
                case 'edit-stream':
                    eventBus.emit('stream:edit', { streamId });
                    break;
                case 'delete-stream':
                    eventBus.emit('stream:delete', { streamId });
                    break;
            }
        });
    }

    updateStatus(status) {
        this.stream.status = status;
        const newElement = this.createElement();
        this.element.replaceWith(newElement);
        this.element = newElement;
        this.setupEventListeners();
    }

    escapeHtml(text) {
        const div = document.createElement('div');
        div.textContent = text;
        return div.innerHTML;
    }

    extractFileName(path) {
        return path.split('/').pop() || path;
    }

    formatBitrate(bitrate) {
        if (bitrate >= 1000) {
            return `${(bitrate / 1000).toFixed(1)} Mbps`;
        }
        return `${bitrate} kbps`;
    }
}

// 表单管理器
class FormManager {
    constructor() {
        this.forms = new Map();
        this.init();
    }

    init() {
        // 添加推流表单
        const addForm = document.getElementById('add-stream-form');
        if (addForm) {
            addForm.addEventListener('submit', (e) => {
                e.preventDefault();
                this.handleAddStreamForm(e.target);
            });
        }

        // 设置表单
        const settingsForm = document.getElementById('settings-form');
        if (settingsForm) {
            settingsForm.addEventListener('submit', (e) => {
                e.preventDefault();
                this.handleSettingsForm(e.target);
            });
        }
    }

    handleAddStreamForm(form) {
        const formData = new FormData(form);
        const streamData = {
            name: formData.get('name'),
            video_path: formData.get('video_path'),
            rtsp_url: formData.get('rtsp_url'),
            codec: formData.get('codec') || 'copy',
            bitrate: formData.get('bitrate') ? parseInt(formData.get('bitrate')) : null,
            resolution: formData.get('resolution') || null,
            loop_count: formData.get('loop_count') ? parseInt(formData.get('loop_count')) : null
        };

        if (this.validateStreamForm(streamData)) {
            eventBus.emit('stream:add', { streamData });
            modalManager.close('add-stream');
            form.reset();
        }
    }

    handleSettingsForm(form) {
        const formData = new FormData(form);
        const settings = {
            ffmpeg_path: formData.get('ffmpeg_path'),
            mediakit_enabled: formData.get('mediakit_enabled') === 'on',
            mediakit_rtsp_port: parseInt(formData.get('mediakit_rtsp_port')),
            mediakit_http_port: parseInt(formData.get('mediakit_http_port'))
        };

        eventBus.emit('settings:save', { settings });
        modalManager.close('settings');
    }

    validateStreamForm(streamData) {
        if (!streamData.name || !streamData.video_path || !streamData.rtsp_url) {
            showToast('请填写所有必填字段', 'error');
            return false;
        }

        if (!streamData.rtsp_url.startsWith('rtsp://')) {
            showToast('RTSP地址必须以 rtsp:// 开头', 'error');
            return false;
        }

        return true;
    }
}

// API 客户端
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

    // 流管理
    async getStreams() {
        return this.request('/streams');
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

    // 系统状态
    async getSystemStatus() {
        return this.request('/system/status');
    }

    // 视频元数据
    async getVideoMetadata(videoPath) {
        return this.request(`/video/metadata?path=${encodeURIComponent(videoPath)}`);
    }

     // Config Management
    async getStreamsConfig() {
        return this.request('/config/streams');
    }

    async saveStreamsConfig() {
        return this.request('/config/streams/save', {
            method: 'POST'
        });
    }

    async loadStreamsConfig() {
        return this.request('/config/streams/load', {
            method: 'POST'
        });
    }

    async resetStreamsConfig() {
        return this.request('/config/streams/reset', {
            method: 'POST'
        });
    }
}

// 主应用类
class StreamToolApp {
    constructor() {
        this.apiClient = new ApiClient();
        this.modalManager = null;
        this.formManager = null;
        this.init();
    }

    async init() {
        if (AppState.isInitialized) {
            console.log('App already initialized');
            return;
        }

        console.log('Initializing RTSP Stream Tool App...');
        
        try {
            // 初始化管理器
            this.modalManager = new ModalManager();
            this.formManager = new FormManager();
            
            // 设置全局访问
            window.modalManager = this.modalManager;
            window.app = this;

            // 设置事件监听器
            this.setupEventListeners();
            
            // 初始化WebSocket连接
            this.initializeWebSocket();
            
            // 加载初始数据
            await this.loadInitialData();
            
            // 设置定期更新
            this.setupPeriodicUpdates();
            
            AppState.isInitialized = true;
            console.log('App initialized successfully');
            
            // 显示欢迎消息
            this.showWelcomeMessage();
            
        } catch (error) {
            console.error('Failed to initialize app:', error);
            if (typeof showToast !== 'undefined') {
                showToast('应用初始化失败', 'error');
            } else {
                console.error('showToast not available');
            }
        }
    }

    setupEventListeners() {
        // 保存当前this引用
        const self = this;
        
        // 重构全局按钮事件委托，只处理全局操作按钮
        document.addEventListener('click', function(e) {
            // 只处理有 data-action 属性的按钮，且确保不是流卡片内部的按钮
            const target = e.target;
            const action = target.dataset.action;
            
            console.log("target.closest('.stream-card'):", target.closest('.stream-card'));
            // 如果点击的按钮在流卡片内，则让StreamCard的事件处理
            if (target.closest('.stream-card')) {
                console.log("StreamCard will handle the event");
                return; // 让StreamCard处理
            }
            
            if (!action) {
                console.log("no action, check parentWithAction");
                // 检查父元素是否有data-action
                const parentWithAction = target.closest('[data-action]');
                if (!parentWithAction || parentWithAction.closest('.stream-card')) {
                    console.log("parentWithAction is in stream-card, return");
                    return; // 不在流卡片内或没有action属性
                }
                const parentAction = parentWithAction.dataset.action;
                if (parentAction) {
                    console.log("handle parentWithAction:", parentAction, parentWithAction);
                    handleAction(self, parentAction, parentWithAction);
                }
                else {
                    console.log("no parentWithAction or parentWithAction is in stream-card");
                }
                return;
            }
            
            handleAction(self, action, target);
        });

        function handleAction(appInstance, action, target) {
            console.log('Global button clicked:', action, target);
            
            try {
                switch (action) {
                    case 'save-stream':
                        console.log("call handleEditFormSubmit");
                        appInstance.handleEditFormSubmit();
                        break;
                    case 'add-stream':
                        if (appInstance.modalManager) {
                            appInstance.modalManager.open('add-stream');
                        } else {
                            console.error('Modal manager not available');
                        }
                        break;
                    case 'open-settings':
                        if (appInstance.modalManager) {
                            appInstance.modalManager.open('settings');
                        } else {
                            console.error('Modal manager not available');
                        }
                        break;
                    case 'refresh':
                        appInstance.refreshData();
                        break;
                    case 'batch-start':
                        appInstance.batchStreamOperation('start');
                        break;
                    case 'batch-stop':
                        appInstance.batchStreamOperation('stop');
                        break;
                    case 'save-config':
                        appInstance.saveConfig();
                        break;
                    case 'browse-video':
                        appInstance.browseVideoFile();
                        break;
                    case 'close-modal':
                        if (appInstance.modalManager) {
                            // 找到对应的模态框并关闭
                            const modal = target.closest('.modal');
                            if (modal) {
                                const modalId = modal.dataset.modal || modal.id;
                                appInstance.modalManager.close(modalId);
                            }
                        }
                        break;
                }
            } catch (error) {
                console.error('Error handling button click:', error);
                if (typeof showToast !== 'undefined') {
                    showToast('操作失败', 'error');
                }
            }
        }

        // 事件总线监听器
        eventBus.on('stream:add', ({ streamData }) => this.addStream(streamData));
        eventBus.on('stream:toggle', ({ streamId }) => this.toggleStream(streamId));
        eventBus.on('stream:restart', ({ streamId }) => this.restartStream(streamId));
        eventBus.on('stream:delete', ({ streamId }) => this.deleteStream(streamId));
        eventBus.on('stream:edit', ({ streamId }) => this.editStream(streamId));
        eventBus.on('video:preview', ({ videoPath }) => this.previewVideo(videoPath));
        eventBus.on('settings:save', ({ settings }) => this.saveSettings(settings));

        // 键盘快捷键
        document.addEventListener('keydown', (e) => {
            if ((e.ctrlKey || e.metaKey) && e.key === 'n') {
                e.preventDefault();
                this.modalManager.open('add-stream');
            }
            if (e.key === 'Escape') {
                this.modalManager.closeAll();
            }
        });

        // 窗口事件
        window.addEventListener('beforeunload', () => this.cleanup());
    }

    initializeWebSocket() {
        if (window.wsClient) {
            // 使用命名空间正确的WebSocket客户端
            const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
            const wsUrl = `${protocol}//${window.location.host}/ws`;
            
            window.wsClient.onConnect(() => {
                console.log('WebSocket connected');
            });

            window.wsClient.onMessage('stream_status_update', (data) => {
                this.handleWebSocketMessage(data);
            });

            window.wsClient.onMessage('system_status_update', (data) => {
                this.handleWebSocketMessage(data);
            });

            window.wsClient.onDisconnect(() => {
                console.log('WebSocket disconnected');
            });

            window.wsClient.onError((error) => {
                console.error('WebSocket error:', error);
            });

            // 尝试连接
            window.wsClient.connect(wsUrl);
        } else {
            console.warn('WebSocket client not available');
        }
    }

    handleWebSocketMessage(data) {
        try {
            switch (data.type) {
                case 'stream_status_update':
                    this.handleStreamStatusUpdate(data.payload);
                    break;
                case 'system_status_update':
                    this.handleSystemStatusUpdate(data.payload);
                    break;
                default:
                    console.log('Unknown WebSocket message type:', data.type);
            }
        } catch (error) {
            console.error('Error handling WebSocket message:', error);
        }
    }

    handleStreamStatusUpdate(streamData) {
        const streamId = streamData.id;
        if (AppState.streams.has(streamId)) {
            const stream = AppState.streams.get(streamId);
            stream.status = streamData.status;
            AppState.streams.set(streamId, stream);
            
            // 更新UI
            const card = document.querySelector(`[data-stream-id="${streamId}"]`);
            if (card) {
                const streamCard = new StreamCard(stream);
                card.replaceWith(streamCard.element);
            }
        }
    }

    handleSystemStatusUpdate(systemData) {
        AppState.systemStatus = systemData;
        this.updateSystemStatus();
    }

    async loadInitialData() {
        try {
            // 加载流数据
            const streamsResponse = await this.apiClient.getStreams();
            AppState.streams.clear();
            streamsResponse.data.forEach(stream => {
                AppState.streams.set(stream.id, stream);
            });

            // 加载系统状态
            const systemResponse = await this.apiClient.getSystemStatus();
            AppState.systemStatus = systemResponse.data;

            // 渲染UI
            this.renderStreams();
            this.updateSystemStatus();

        } catch (error) {
            console.error('Failed to load initial data:', error);
            throw error;
        }
    }

    setupPeriodicUpdates() {
        // 更新系统状态
        const systemInterval = setInterval(async () => {
            try {
                const response = await this.apiClient.getSystemStatus();
                AppState.systemStatus = response.data;
                this.updateSystemStatus();
            } catch (error) {
                console.error('Failed to update system status:', error);
            }
        }, 5000);
        
        AppState.updateIntervals.set('system', systemInterval);

        // 更新流状态
        const streamInterval = setInterval(async () => {
            await this.updateStreamStatuses();
        }, 2000);
        
        AppState.updateIntervals.set('streams', streamInterval);
    }

    renderStreams() {
        const container = document.getElementById('streams-grid');
        if (!container) return;

        if (AppState.streams.size === 0) {
            container.innerHTML = `
                <div class="empty-state">
                    <i class="fas fa-video-slash"></i>
                    <h3>暂无推流</h3>
                    <p>点击"添加推流"按钮创建第一个推流任务</p>
                    <button class="btn btn-primary" data-action="add-stream">
                        <i class="fas fa-plus"></i> 添加推流
                    </button>
                </div>
            `;
            return;
        }

        container.innerHTML = '';
        AppState.streams.forEach(stream => {
            const card = new StreamCard(stream);
            container.appendChild(card.element);
        });
    }

    async updateStreamStatuses() {
        for (const [streamId, stream] of AppState.streams) {
            try {
                const statusResponse = await this.apiClient.getStreamStatus(streamId);
                const newStatus = statusResponse.data;
                
                // 如果状态发生变化，更新流数据
                if (JSON.stringify(stream.status) !== JSON.stringify(newStatus)) {
                    stream.status = newStatus;
                    AppState.streams.set(streamId, stream);
                    
                    // 更新UI
                    const card = document.querySelector(`[data-stream-id="${streamId}"]`);
                    if (card) {
                        const streamCard = new StreamCard(stream);
                        card.replaceWith(streamCard.element);
                    }
                }
            } catch (error) {
                console.error(`Failed to update status for stream ${streamId}:`, error);
            }
        }
    }

    updateSystemStatus() {
        if (!AppState.systemStatus) return;

        // 更新MediaKit状态
        const mediakitStatus = document.getElementById('mediakit-status');
        if (mediakitStatus) {
            const status = AppState.systemStatus.mediakit_status;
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

        // 更新活动推流数
        const activeStreamsElement = document.getElementById('active-streams');
        if (activeStreamsElement) {
            activeStreamsElement.textContent = AppState.systemStatus.active_streams || 0;
        }

        // 更新CPU使用率
        const cpuUsageElement = document.getElementById('cpu-usage');
        if (cpuUsageElement) {
            cpuUsageElement.textContent = `${AppState.systemStatus.cpu_usage || 0}%`;
        }

        // 更新内存使用率
        const memoryUsageElement = document.getElementById('memory-usage');
        if (memoryUsageElement) {
            const memoryPercentage = AppState.systemStatus.total_memory > 0 
                ? Math.round((AppState.systemStatus.memory_usage / AppState.systemStatus.total_memory) * 100)
                : 0;
            memoryUsageElement.textContent = `${memoryPercentage}%`;
        }
    }

    async addStream(streamData) {
        try {
            showLoadingSpinner();
            const response = await this.apiClient.createStream(streamData);
            const newStream = response.data;
            
            AppState.streams.set(newStream.id, newStream);
            this.renderStreams();
            
            showToast('推流添加成功', 'success');
        } catch (error) {
            console.error('Failed to add stream:', error);
            showToast('添加推流失败', 'error');
        } finally {
            hideLoadingSpinner();
        }
    }

    async toggleStream(streamId) {
        try {
            console.log("toggleStream id: ", streamId);
            const stream = AppState.streams.get(streamId);
            if (!stream) return;

            console.log("toggleStream: ", stream);

            if (stream.status.is_running) {
                await this.apiClient.stopStream(streamId);
            } else {
                await this.apiClient.startStream(streamId);
            }
            
            // 等待一下让服务器处理，然后刷新状态
            setTimeout(() => this.loadInitialData(), 500);
        } catch (error) {
            console.error('Failed to toggle stream:', error);
            showToast('操作失败', 'error');
        }
    }

    async restartStream(streamId) {
        try {
            showLoadingSpinner();
            await this.apiClient.restartStream(streamId);
            
            setTimeout(() => this.loadInitialData(), 500);
            showToast('推流重启成功', 'success');
        } catch (error) {
            console.error('Failed to restart stream:', error);
            showToast('重启失败', 'error');
        } finally {
            hideLoadingSpinner();
        }
    }

    async deleteStream(streamId) {
        if (!confirm('确定要删除这个推流吗？此操作不可撤销。')) {
            return;
        }

        try {
            showLoadingSpinner();
            await this.apiClient.deleteStream(streamId);
            
            AppState.streams.delete(streamId);
            this.renderStreams();
            
            showToast('推流删除成功', 'success');
        } catch (error) {
            console.error('Failed to delete stream:', error);
            showToast('删除失败', 'error');
        } finally {
            hideLoadingSpinner();
        }
    }

    editStream(streamId) {
        const stream = AppState.streams.get(streamId);
        if (!stream) {
            console.error('Stream not found for editing:', streamId);
            showToast('推流数据未找到', 'error');
            return;
        }

        // 保存当前编辑的流ID
        this.currentEditingStreamId = streamId;
        
        // 创建或获取编辑模态框
        let editModal = document.getElementById('edit-stream-modal');
        if (!editModal) {
            editModal = this.createEditModal();
            document.body.appendChild(editModal);
            this.modalManager.modals.set('edit-stream', editModal);
        }

        // 清除之前可能存在的active状态
        document.querySelectorAll('.stream-card.active').forEach(card => {
            card.classList.remove('active');
        });
        
        // 设置当前卡片的active状态
        const currentCard = document.querySelector(`[data-stream-id="${streamId}"]`);
        if (currentCard) {
            currentCard.classList.add('active');
        }

        // 填充表单数据
        this.populateEditForm(stream);

        // 打开模态框
        this.modalManager.open('edit-stream');
        
        console.log('Edit stream modal opened for:', streamId);
    }

    createEditModal() {
        const modal = document.createElement('div');
        modal.id = 'edit-stream-modal';
        modal.className = 'modal';
        modal.dataset.modal = 'edit-stream';
        
        modal.innerHTML = `
            <div class="modal-content">
                <div class="modal-header">
                    <h3>编辑推流配置</h3>
                    <button class="modal-close" data-action="close-modal">&times;</button>
                </div>
                <div class="modal-body">
                    <form id="edit-stream-form">
                        <div class="form-group">
                            <label for="edit-name">推流名称</label>
                            <input type="text" id="edit-name" name="name" required>
                        </div>
                        <div class="form-group">
                            <label for="edit-video-path">视频文件路径</label>
                            <div class="input-group">
                                <input type="text" id="edit-video-path" name="video_path" required>
                                <button type="button" class="btn btn-outline" data-action="browse-video">
                                    <i class="fas fa-folder-open"></i>
                                </button>
                            </div>
                        </div>
                        <div class="form-group">
                            <label for="edit-rtsp-url">RTSP地址</label>
                            <input type="text" id="edit-rtsp-url" name="rtsp_url" required>
                        </div>
                        <div class="form-row">
                            <div class="form-group">
                                <label for="edit-codec">编码格式</label>
                                <select id="edit-codec" name="codec">
                                    <option value="copy">不转码 (copy)</option>
                                    <option value="h264">H.264</option>
                                    <option value="h265">H.265</option>
                                </select>
                            </div>
                            <div class="form-group">
                                <label for="edit-bitrate">比特率 (kbps)</label>
                                <input type="number" id="edit-bitrate" name="bitrate" min="100" step="100">
                            </div>
                        </div>
                        <div class="form-row">
                            <div class="form-group">
                                <label for="edit-resolution">分辨率</label>
                                <input type="text" id="edit-resolution" name="resolution" placeholder="1920x1080">
                            </div>
                            <div class="form-group">
                                <label for="edit-loop-count">循环次数 (0=无限)</label>
                                <input type="number" id="edit-loop-count" name="loop_count" min="0" value="0">
                            </div>
                        </div>
                    </form>
                </div>
                <div class="modal-footer">
                    <button class="btn btn-secondary" data-action="close-modal">取消</button>
                    <button class="btn btn-primary" data-action="save-stream">保存更改</button>
                </div>
            </div>
        `;

        // 设置表单提交事件
        // 注意：save-stream 事件在 setupEventListeners 中通过事件委托处理
        // 这里不再重复添加事件监听器

        return modal;
    }

    populateEditForm(stream) {
        const form = document.getElementById('edit-stream-form');
        if (!form) return;

        form.elements['name'].value = stream.name || '';
        form.elements['video_path'].value = stream.video_path || '';
        form.elements['rtsp_url'].value = stream.rtsp_url || '';
        form.elements['codec'].value = stream.codec || 'copy';
        form.elements['bitrate'].value = stream.bitrate || '';
        form.elements['resolution'].value = stream.resolution || '';
        form.elements['loop_count'].value = stream.loop_count || 0;
    }

    async handleEditFormSubmit() {
        console.log('handleEditFormSubmit triggered');
        const form = document.getElementById('edit-stream-form');
        if (!form) {
            console.error('Edit form not found');
            showToast('编辑表单未找到', 'error');
            return;
        }

        // 正确获取表单数据并调试显示
        const formData = new FormData(form);
        const formDataObject = {};
        for (let [key, value] of formData.entries()) {
            formDataObject[key] = value;
        }
        console.log("Edit Form Data:", formDataObject);
        
        const streamId = this.getCurrentEditingStreamId();
        console.log("Stream ID:", streamId);
        
        if (!streamId) {
            console.error('无法获取当前编辑的流ID');
            showToast('无法识别要编辑的推流，请重新选择', 'error');
            return;
        }

        const streamData = {
            name: formDataObject['name'],
            video_path: formDataObject['video_path'],
            rtsp_url: formDataObject['rtsp_url'],
            codec: formDataObject['codec'] || 'copy',
            bitrate: formDataObject['bitrate'] ? parseInt(formDataObject['bitrate']) : null,
            resolution: formDataObject['resolution'] || null,
            loop_count: formDataObject['loop_count'] ? parseInt(formDataObject['loop_count']) : null
        };

        console.log('Processed stream data:', streamData);

        if (!this.formManager.validateStreamForm(streamData)) {
            console.log('Form validation failed, streamData:', streamData);
            showToast('表单验证失败，请检查输入', 'error');
            return;
        }

        try {
            showLoadingSpinner();
            const response = await this.apiClient.updateStream(streamId, streamData);
            const updatedStream = response.data;
            
            // 更新本地状态
            AppState.streams.set(streamId, updatedStream);
            this.renderStreams();
            
            // 关闭模态框
            this.modalManager.close('edit-stream');
            showToast('推流更新成功', 'success');
        } catch (error) {
            console.error('Failed to update stream:', error);
            showToast('更新推流失败', 'error');
        } finally {
            hideLoadingSpinner();
        }
    }

    getCurrentEditingStreamId() {
        const modal = document.getElementById('edit-stream-modal');
        if (!modal) {
            console.error('Edit modal not found');
            return null;
        }
        
        // 查找带有当前编辑状态的流卡片
        const activeCard = document.querySelector('.stream-card.active');
        if (activeCard) {
            return activeCard.dataset.streamId;
        }
        
        // 如果没有active状态的卡片，尝试从当前显示的编辑表单中推断
        const streamInEditing = this.currentEditingStreamId;
        if (streamInEditing) {
            return streamInEditing;
        }
        
        // 最后尝试从AppState中找到与当前表单数据匹配的流
        const form = document.getElementById('edit-stream-form');
        if (form) {
            const nameInput = form.querySelector('input[name="name"]');
            if (nameInput && nameInput.value) {
                // 根据名称查找匹配的流
                for (const [id, stream] of AppState.streams) {
                    if (stream.name === nameInput.value) {
                        return id;
                    }
                }
            }
        }
        
        console.error('Cannot determine current editing stream ID');
        return null;
    }

    previewVideo(videoPath) {
        const modal = document.getElementById('video-preview-modal');
        const video = document.getElementById('preview-video');
        
        if (video && videoPath) {
            video.src = `/api/video_files${videoPath}`;
            this.modalManager.open('video-preview');
            
            video.onerror = () => {
                showToast('无法加载视频文件', 'error');
                this.modalManager.close('video-preview');
            };
        }
    }

    saveSettings(settings) {
        console.log('Saving settings:', settings);
        // 这里可以实现设置保存功能
        showToast('设置已保存', 'success');
    }

    async batchStreamOperation(operation) {
        const streamIds = Array.from(AppState.streams.keys());
        
        if (streamIds.length === 0) {
            showToast('没有可操作的推流', 'warning');
            return;
        }

        showLoadingSpinner();
        
        try {
            const promises = streamIds.map(streamId => {
                if (operation === 'start') {
                    return this.apiClient.startStream(streamId);
                } else {
                    return this.apiClient.stopStream(streamId);
                }
            });

            await Promise.allSettled(promises);
            showToast(`批量${operation === 'start' ? '启动' : '停止'}操作完成`, 'success');
            
            setTimeout(() => this.loadInitialData(), 1000);
        } catch (error) {
            console.error('Batch operation failed:', error);
            showToast('批量操作失败', 'error');
        } finally {
            hideLoadingSpinner();
        }
    }

    browseVideoFile() {
        const input = document.createElement('input');
        input.type = 'file';
        input.accept = 'video/*';
        
        input.addEventListener('change', (e) => {
            const file = e.target.files[0];
            if (file) {
                const videoPathInput = document.getElementById('video-path');
                
                // 尝试获取文件路径
                let filePath = this.getFilePath(file);
                
                // 如果无法获取绝对路径，提供手动输入选项
                if (!filePath || filePath === file.name) {
                    filePath = file.name;
                    this.showPathInputDialog(file.name, (fullPath) => {
                        if (fullPath) {
                            videoPathInput.value = fullPath;
                            showToast(`已设置文件路径: ${fullPath}`, 'success');
                        } else {
                            videoPathInput.value = file.name;
                            showToast(`已选择文件: ${file.name}，请手动确认路径`, 'warning');
                        }
                    }, file); // 传递原始文件对象
                } else {
                    videoPathInput.value = filePath;
                    showToast(`已选择文件: ${filePath}`, 'success');
                }
            }
        });
        
        input.click();
    }

    getFilePath(file) {
        // 尝试多种方法获取文件路径
        try {
            // 方法1: 检查file对象是否有path属性（某些浏览器支持）
            if (file.path) {
                return file.path;
            }
            
            // 方法2: 检查file对象的webkitRelativePath
            if (file.webkitRelativePath) {
                return file.webkitRelativePath;
            }
            
            // 方法3: 尝试从File对象获取更多信息
            if (file.mozFullPath) {
                return file.mozFullPath;
            }
            
            // 浏览器安全限制，无法获取绝对路径
            return file.name;
        } catch (error) {
            console.warn('无法获取文件完整路径:', error);
            return file.name;
        }
    }

    showPathInputDialog(fileName, callback, originalFile = null) {
        // 创建路径输入对话框
        const modal = document.createElement('div');
        modal.className = 'modal show';
        modal.innerHTML = `
            <div class="modal-content">
                <div class="modal-header">
                    <h3>设置视频文件路径</h3>
                    <button class="modal-close" onclick="this.closest('.modal').remove()">&times;</button>
                </div>
                <div class="modal-body">
                    <p>已选择文件: <strong>${fileName}</strong></p>
                    <p>由于浏览器安全限制，无法自动获取文件的绝对路径。</p>
                    
                    <div class="form-group">
                        <label>
                            <input type="radio" name="path-option" value="manual" checked>
                            手动输入完整路径
                        </label>
                        <input type="text" id="manual-path-input" 
                               placeholder="例如: /Users/username/videos/example.mp4" 
                               value="${fileName}"
                               style="width: 100%; padding: 8px; margin: 10px 0;">
                    </div>
                    <div class="form-group">
                        <label>
                            <input type="radio" name="path-option" value="upload">
                            上传文件到服务器（推荐）
                        </label>
                        <p style="font-size: 0.875rem; color: #666; margin: 5px 0;">
                            将文件上传到服务器的视频资源目录，确保文件可访问
                        </p>
                        <div id="upload-options" style="display: none; padding: 10px; background: #f8f9fa; border-radius: 4px;">
                            <div class="form-group">
                                <label>目标文件名：</label>
                                <input type="text" id="target-filename" value="${fileName}" 
                                       style="width: 100%; padding: 8px; margin: 5px 0;">
                            </div>
                            <div class="form-group">
                                <label>
                                    <input type="checkbox" id="auto-rename" checked>
                                    如果文件名冲突，自动重命名
                                </label>
                            </div>
                            <div class="form-group">
                                <label>文件大小限制：</label>
                                <span style="color: #666; font-size: 0.875rem;">最大 100MB</span>
                            </div>
                        </div>
                    </div>
                </div>
                <div class="modal-footer">
                    <button class="btn btn-secondary" onclick="this.closest('.modal').remove()">取消</button>
                    <button class="btn btn-primary" onclick="confirmPath()">确认</button>
                </div>
            </div>
        `;
        
        // 添加到页面
        document.body.appendChild(modal);
        
        // 设置选项切换事件
        const pathOptions = modal.querySelectorAll('input[name="path-option"]');
        const uploadOptions = document.getElementById('upload-options');
        const manualInput = document.getElementById('manual-path-input');
        
        pathOptions.forEach(option => {
            option.addEventListener('change', () => {
                if (option.value === 'upload') {
                    uploadOptions.style.display = 'block';
                    manualInput.style.display = 'none';
                } else {
                    uploadOptions.style.display = 'none';
                    manualInput.style.display = 'block';
                }
            });
        });
        
        // 聚焦到输入框
        setTimeout(() => {
            document.getElementById('manual-path-input').focus();
            document.getElementById('manual-path-input').select();
        }, 100);
        
        // 确认按钮处理
        window.confirmPath = async function() {
            const selectedOption = modal.querySelector('input[name="path-option"]:checked').value;
            
            if (selectedOption === 'manual') {
                // 手动输入路径
                const pathInput = document.getElementById('manual-path-input');
                const fullPath = pathInput.value.trim();
                
                if (!fullPath) {
                    showToast('请输入文件路径', 'error');
                    return;
                }
                
                modal.remove();
                callback(fullPath);
            } else {
                // 上传文件选项
                if (originalFile) {
                    // 如果有原始文件，直接使用
                    await handleFileUpload(originalFile, callback, modal);
                } else {
                    // 否则需要重新选择文件
                    const fileInput = document.createElement('input');
                    fileInput.type = 'file';
                    fileInput.accept = 'video/*';
                    
                    fileInput.addEventListener('change', async (e) => {
                        const selectedFile = e.target.files[0];
                        if (selectedFile) {
                            await handleFileUpload(selectedFile, callback, modal);
                        }
                    });
                    
                    fileInput.click();
                }
            }
        };
        
        // 文件上传处理函数
        async function handleFileUpload(file, callback, modal) {
            const targetFilename = document.getElementById('target-filename').value.trim();
            const autoRename = document.getElementById('auto-rename').checked;
            
            if (!targetFilename) {
                showToast('请输入目标文件名', 'error');
                return;
            }
            
            try {
                showLoadingSpinner();
                
                // 检查文件大小限制
                if (file.size > 100 * 1024 * 1024) { // 100MB
                    throw new Error('文件大小超过100MB限制');
                }
                
                // 检查文件名是否包含扩展名
                const fileExtension = file.name.split('.').pop();
                let finalFilename = targetFilename;
                if (!finalFilename.endsWith(`.${fileExtension}`)) {
                    finalFilename = `${finalFilename}.${fileExtension}`;
                }
                
                // 创建FormData用于文件上传
                const formData = new FormData();
                formData.append('file', file);
                formData.append('target_filename', finalFilename);
                formData.append('auto_rename', autoRename ? 'true' : 'false');
                
                // 调用API上传文件
                const response = await fetch('/api/files/upload', {
                    method: 'POST',
                    body: formData
                });
                
                const result = await response.json();
                
                if (!response.ok) {
                    throw new Error(result.error || '文件上传失败');
                }
                
                modal.remove();
                callback(result.path); // 返回上传后的相对路径
                showToast(`文件已成功上传到: ${result.path}`, 'success');
                
            } catch (error) {
                console.error('File upload failed:', error);
                
                if (error.message.includes('conflict') && !autoRename) {
                    // 文件名冲突，询问用户是否重命名
                    if (confirm(`文件名 "${targetFilename}" 已存在。是否自动重命名？`)) {
                        document.getElementById('auto-rename').checked = true;
                        await handleFileUpload(file, callback, modal);
                        return;
                    }
                } else {
                    showToast(`文件上传失败: ${error.message}`, 'error');
                }
            } finally {
                hideLoadingSpinner();
            }
        }
        
        // 回车确认
        document.getElementById('manual-path-input').addEventListener('keypress', (e) => {
            if (e.key === 'Enter') {
                window.confirmPath();
            }
        });
        
        document.getElementById('target-filename').addEventListener('keypress', (e) => {
            if (e.key === 'Enter') {
                window.confirmPath();
            }
        });
    }

    async refreshData() {
        try {
            showLoadingSpinner();
            await this.loadInitialData();
            showToast('数据已刷新', 'success');
        } catch (error) {
            console.error('Failed to refresh data:', error);
            showToast('刷新失败', 'error');
        } finally {
            hideLoadingSpinner();
        }
    }

    showWelcomeMessage() {
        const hasVisitedBefore = localStorage.getItem('stream-tool-visited');
        
        if (!hasVisitedBefore) {
            setTimeout(() => {
                showToast('欢迎使用RTSP视频流推流工具！', 'info');
                localStorage.setItem('stream-tool-visited', 'true');
            }, 1000);
        }
    }
    async saveConfig() {
        try {
            showLoadingSpinner();
            
            // 使用全局的 API 实例保存配置
            const response = await this.apiClient.saveStreamsConfig();
            
            if (response && response.data) {
                const configInfo = response.data;
                showToast(`配置保存成功！已保存 ${configInfo.stream_count || 0} 个推流到 ${configInfo.path || 'config/streams.toml'}`, 'success');
                
                console.log('Configuration saved successfully:', configInfo);
            } else {
                showToast('配置保存成功！', 'success');
            }
            
        } catch (error) {
            console.error('Failed to save configuration:', error);
            showToast(`保存配置失败: ${error.message}`, 'error');
        } finally {
            hideLoadingSpinner();
        }
    }

    cleanup() {
        console.log('Cleaning up app...');
        
        // 清理定时器
        AppState.updateIntervals.forEach((interval, key) => {
            clearInterval(interval);
        });
        AppState.updateIntervals.clear();
    }
}

// 工具函数
function showLoadingSpinner() {
    const loading = document.getElementById('loading');
    if (loading) {
        loading.style.display = 'flex';
    }
}

function hideLoadingSpinner() {
    const loading = document.getElementById('loading');
    if (loading) {
        loading.style.display = 'none';
    }
}

function showToast(message, type = 'info', duration = 3000) {
    const container = document.getElementById('toast-container');
    if (!container) return;

    const toast = document.createElement('div');
    toast.className = `toast toast-${type}`;
    toast.innerHTML = `
        <div class="toast-content">
            <i class="fas ${getToastIcon(type)}"></i>
            <span>${message}</span>
        </div>
        <button class="toast-close">&times;</button>
    `;

    container.appendChild(toast);

    // 关闭按钮
    toast.querySelector('.toast-close').addEventListener('click', () => {
        toast.remove();
    });

    // 自动关闭
    setTimeout(() => {
        if (toast.parentNode) {
            toast.remove();
        }
    }, duration);
}

function getToastIcon(type) {
    switch (type) {
        case 'success': return 'fa-check-circle';
        case 'error': return 'fa-exclamation-circle';
        case 'warning': return 'fa-exclamation-triangle';
        default: return 'fa-info-circle';
    }
}

// 初始化应用
document.addEventListener('DOMContentLoaded', () => {
    const app = new StreamToolApp();
});

// 错误处理
window.addEventListener('error', (e) => {
    console.error('Global error:', e.error);
    if (typeof showToast !== 'undefined') {
        showToast('发生了一个错误', 'error');
    }
});

window.addEventListener('unhandledrejection', (e) => {
    console.error('Unhandled promise rejection:', e.reason);
    if (typeof showToast !== 'undefined') {
        showToast('发生了一个未处理的错误', 'error');
    }
});