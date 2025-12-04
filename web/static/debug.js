// 调试脚本 - 用于测试按钮点击功能
console.log('Debug script loaded');

// 等待DOM加载完成
document.addEventListener('DOMContentLoaded', () => {
    console.log('DOM loaded, setting up debug listeners');
    
    // 添加调试点击监听器
    document.addEventListener('click', (e) => {
        console.log('Click detected:', {
            target: e.target,
            tagName: e.target.tagName,
            className: e.target.className,
            dataset: e.target.dataset,
            innerHTML: e.target.innerHTML
        });
        
        // 检查是否有data-action属性
        if (e.target.dataset.action) {
            console.log('Action found:', e.target.dataset.action);
        } else {
            // 检查父元素
            let parent = e.target.parentElement;
            while (parent && parent !== document) {
                if (parent.dataset.action) {
                    console.log('Action found in parent:', parent.dataset.action);
                    break;
                }
                parent = parent.parentElement;
            }
        }
    });
    
    // 测试按钮是否存在
    const addBtn = document.getElementById('add-stream-btn');
    const settingsBtn = document.getElementById('settings-btn');
    
    console.log('Add button found:', !!addBtn, addBtn);
    console.log('Settings button found:', !!settingsBtn, settingsBtn);
    
    // 手动添加点击测试
    if (addBtn) {
        addBtn.addEventListener('click', (e) => {
            console.log('Add button clicked directly');
            alert('Add button clicked!');
        });
    }
    
    if (settingsBtn) {
        settingsBtn.addEventListener('click', (e) => {
            console.log('Settings button clicked directly');
            alert('Settings button clicked!');
        });
    }
    
    // 检查模态框是否存在
    const addModal = document.getElementById('add-stream-modal');
    const settingsModal = document.getElementById('settings-modal');
    
    console.log('Add modal found:', !!addModal);
    console.log('Settings modal found:', !!settingsModal);
    
    // 测试模态框显示
    window.testShowModal = function(modalId) {
        console.log('Testing modal show:', modalId);
        const modal = document.getElementById(modalId);
        if (modal) {
            modal.classList.add('show');
            console.log('Modal shown');
        } else {
            console.error('Modal not found:', modalId);
        }
    };
    
    window.testHideModal = function(modalId) {
        console.log('Testing modal hide:', modalId);
        const modal = document.getElementById(modalId);
        if (modal) {
            modal.classList.remove('show');
            console.log('Modal hidden');
        } else {
            console.error('Modal not found:', modalId);
        }
    };
    
    console.log('Debug setup complete. Use testShowModal() and testHideModal() to test modals');
});