use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use std::collections::HashMap;
use tokio::sync::RwLock as TokioRwLock;
use log::{debug, info, warn, error};
use serde::{Deserialize, Serialize};
use crate::error::{AppError, Result};

pub mod monitor;
pub mod limiter;
pub mod optimizer;

pub use monitor::PerformanceMonitor;
pub use limiter::ResourceLimiter;
pub use optimizer::PerformanceOptimizer;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemMetrics {
    pub timestamp: Instant,
    pub cpu_usage: f64,
    pub memory_usage: u64,
    pub memory_total: u64,
    pub disk_usage: u64,
    pub disk_total: u64,
    pub network_io: NetworkIo,
    pub process_count: u32,
    pub load_average: Option<[f64; 3]>, // 1min, 5min, 15min
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkIo {
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub packets_sent: u64,
    pub packets_received: u64,
}

impl Default for SystemMetrics {
    fn default() -> Self {
        Self {
            timestamp: Instant::now(),
            cpu_usage: 0.0,
            memory_usage: 0,
            memory_total: 0,
            disk_usage: 0,
            disk_total: 0,
            network_io: NetworkIo::default(),
            process_count: 0,
            load_average: None,
        }
    }
}

impl Default for NetworkIo {
    fn default() -> Self {
        Self {
            bytes_sent: 0,
            bytes_received: 0,
            packets_sent: 0,
            packets_received: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamMetrics {
    pub stream_id: String,
    pub timestamp: Instant,
    pub fps: f64,
    pub bitrate: u64,
    pub frames_encoded: u64,
    pub frames_dropped: u64,
    pub encoding_time: Duration,
    pub queue_size: u32,
    pub buffer_size: u64,
    pub network_latency: Option<Duration>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceStats {
    pub system_metrics: SystemMetrics,
    pub stream_metrics: HashMap<String, StreamMetrics>,
    pub total_streams: u32,
    pub active_streams: u32,
    pub total_bitrate: u64,
    pub average_fps: f64,
    pub uptime: Duration,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceLimits {
    pub max_cpu_usage: f64,
    pub max_memory_usage: u64,
    pub max_disk_usage: u64,
    pub max_concurrent_streams: u32,
    pub max_total_bitrate: u64,
    pub max_process_count: u32,
}

impl Default for ResourceLimits {
    fn default() -> Self {
        Self {
            max_cpu_usage: 80.0,        // 80%
            max_memory_usage: 8 * 1024 * 1024 * 1024, // 8GB
            max_disk_usage: 100 * 1024 * 1024 * 1024, // 100GB
            max_concurrent_streams: 10,
            max_total_bitrate: 100 * 1024 * 1024, // 100 Mbps
            max_process_count: 100,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceConfig {
    pub monitoring_enabled: bool,
    pub monitoring_interval: Duration,
    pub limits_enabled: bool,
    pub optimization_enabled: bool,
    pub optimization_interval: Duration,
    pub alert_thresholds: AlertThresholds,
    pub resource_limits: ResourceLimits,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertThresholds {
    pub cpu_warning: f64,
    pub cpu_critical: f64,
    pub memory_warning: f64,
    pub memory_critical: f64,
    pub disk_warning: f64,
    pub disk_critical: f64,
    pub stream_quality_warning: f64,
    pub stream_quality_critical: f64,
}

impl Default for AlertThresholds {
    fn default() -> Self {
        Self {
            cpu_warning: 70.0,
            cpu_critical: 90.0,
            memory_warning: 70.0,
            memory_critical: 90.0,
            disk_warning: 80.0,
            disk_critical: 95.0,
            stream_quality_warning: 0.9, // 90% quality
            stream_quality_critical: 0.8, // 80% quality
        }
    }
}

impl Default for PerformanceConfig {
    fn default() -> Self {
        Self {
            monitoring_enabled: true,
            monitoring_interval: Duration::from_secs(5),
            limits_enabled: true,
            optimization_enabled: true,
            optimization_interval: Duration::from_secs(30),
            alert_thresholds: AlertThresholds::default(),
            resource_limits: ResourceLimits::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum PerformanceAlert {
    CpuHigh { usage: f64, threshold: f64 },
    MemoryHigh { usage: f64, threshold: f64 },
    DiskHigh { usage: f64, threshold: f64 },
    StreamQualityLow { stream_id: String, quality: f64, threshold: f64 },
    ResourceLimitExceeded { resource: String, current: u64, limit: u64 },
    SystemOverload { metrics: SystemMetrics },
}

pub struct PerformanceManager {
    config: Arc<RwLock<PerformanceConfig>>,
    monitor: Arc<PerformanceMonitor>,
    limiter: Arc<ResourceLimiter>,
    optimizer: Arc<PerformanceOptimizer>,
    alerts: Arc<TokioRwLock<Vec<PerformanceAlert>>>,
    stats: Arc<RwLock<PerformanceStats>>,
}

impl PerformanceManager {
    pub fn new(config: PerformanceConfig) -> Result<Self> {
        let config = Arc::new(RwLock::new(config));
        let monitor = Arc::new(PerformanceMonitor::new());
        let limiter = Arc::new(ResourceLimiter::new());
        let optimizer = Arc::new(PerformanceOptimizer::new());
        let alerts = Arc::new(TokioRwLock::new(Vec::new()));
        let stats = Arc::new(RwLock::new(PerformanceStats::default()));

        Ok(Self {
            config,
            monitor,
            limiter,
            optimizer,
            alerts,
            stats,
        })
    }

    /// Start the performance management system
    pub async fn start(&self) -> Result<()> {
        info!("Starting performance management system");

        let config = self.config.read().unwrap().clone();
        
        // Start monitoring if enabled
        if config.monitoring_enabled {
            self.monitor.start(config.monitoring_interval).await?;
        }

        // Start optimization if enabled
        if config.optimization_enabled {
            self.optimizer.start(config.optimization_interval).await?;
        }

        info!("Performance management system started");
        Ok(())
    }

    /// Stop the performance management system
    pub async fn stop(&self) -> Result<()> {
        info!("Stopping performance management system");

        self.monitor.stop().await?;
        self.optimizer.stop().await?;

        info!("Performance management system stopped");
        Ok(())
    }

    /// Get current performance statistics
    pub async fn get_stats(&self) -> PerformanceStats {
        self.stats.read().unwrap().clone()
    }

    /// Get current alerts
    pub async fn get_alerts(&self) -> Vec<PerformanceAlert> {
        self.alerts.read().await.clone()
    }

    /// Clear all alerts
    pub async fn clear_alerts(&self) {
        self.alerts.write().await.clear();
    }

    /// Add a new stream to monitor
    pub async fn add_stream(&self, stream_id: &str) -> Result<()> {
        self.monitor.add_stream(stream_id).await?;
        Ok(())
    }

    /// Remove a stream from monitoring
    pub async fn remove_stream(&self, stream_id: &str) -> Result<()> {
        self.monitor.remove_stream(stream_id).await?;
        self.limiter.remove_stream(stream_id).await?;
        Ok(())
    }

    /// Update stream metrics
    pub async fn update_stream_metrics(&self, stream_id: &str, metrics: StreamMetrics) -> Result<()> {
        self.monitor.update_stream_metrics(stream_id, metrics).await?;
        
        // Check limits
        let config = self.config.read().unwrap().clone();
        if config.limits_enabled {
            if let Err(alert) = self.limiter.check_stream_limits(stream_id, &metrics, &config.resource_limits).await {
                self.add_alert(alert).await;
            }
        }

        Ok(())
    }

    /// Check if a new stream can be started based on resource limits
    pub async fn can_start_stream(&self) -> Result<bool> {
        let config = self.config.read().unwrap().clone();
        
        if !config.limits_enabled {
            return Ok(true);
        }

        let stats = self.get_stats().await;
        Ok(self.limiter.can_start_stream(&stats, &config.resource_limits))
    }

    /// Get resource usage information
    pub async fn get_resource_usage(&self) -> ResourceUsage {
        let stats = self.get_stats().await;
        let config = self.config.read().unwrap().clone();
        
        ResourceUsage {
            cpu_usage: stats.system_metrics.cpu_usage,
            cpu_limit: config.resource_limits.max_cpu_usage,
            memory_usage: stats.system_metrics.memory_usage,
            memory_limit: config.resource_limits.max_memory_usage,
            disk_usage: stats.system_metrics.disk_usage,
            disk_limit: config.resource_limits.max_disk_usage,
            concurrent_streams: stats.active_streams,
            stream_limit: config.resource_limits.max_concurrent_streams,
            total_bitrate: stats.total_bitrate,
            bitrate_limit: config.resource_limits.max_total_bitrate,
        }
    }

    /// Optimize system performance
    pub async fn optimize(&self) -> Result<Vec<String>> {
        let stats = self.get_stats().await;
        let config = self.config.read().unwrap().clone();
        
        self.optimizer.optimize(&stats, &config).await
    }

    /// Add an alert
    async fn add_alert(&self, alert: PerformanceAlert) {
        let mut alerts = self.alerts.write().await;
        alerts.push(alert);
        
        // Keep only the last 100 alerts
        if alerts.len() > 100 {
            alerts.drain(0..alerts.len() - 100);
        }
    }

    /// Update performance statistics
    pub async fn update_stats(&self) -> Result<()> {
        let system_metrics = self.monitor.get_system_metrics().await?;
        let stream_metrics = self.monitor.get_all_stream_metrics().await?;
        
        let total_streams = stream_metrics.len() as u32;
        let active_streams = stream_metrics.values()
            .filter(|m| m.fps > 0.0)
            .count() as u32;
        
        let total_bitrate = stream_metrics.values()
            .map(|m| m.bitrate)
            .sum();
        
        let average_fps = if active_streams > 0 {
            stream_metrics.values()
                .filter(|m| m.fps > 0.0)
                .map(|m| m.fps)
                .sum::<f64>() / active_streams as f64
        } else {
            0.0
        };

        let stats = PerformanceStats {
            system_metrics,
            stream_metrics,
            total_streams,
            active_streams,
            total_bitrate,
            average_fps,
            uptime: Duration::from_secs(0), // TODO: Track actual uptime
        };

        *self.stats.write().unwrap() = stats;
        Ok(())
    }

    /// Get performance recommendations
    pub async fn get_recommendations(&self) -> Vec<String> {
        let stats = self.get_stats().await;
        let config = self.config.read().unwrap().clone();
        let mut recommendations = Vec::new();

        // CPU recommendations
        if stats.system_metrics.cpu_usage > config.alert_thresholds.cpu_warning {
            recommendations.push("Consider reducing video quality or frame rate to lower CPU usage".to_string());
        }

        // Memory recommendations
        let memory_usage_percent = if stats.system_metrics.memory_total > 0 {
            (stats.system_metrics.memory_usage as f64 / stats.system_metrics.memory_total as f64) * 100.0
        } else {
            0.0
        };

        if memory_usage_percent > config.alert_thresholds.memory_warning {
            recommendations.push("Consider reducing concurrent streams or increasing system memory".to_string());
        }

        // Stream quality recommendations
        for (stream_id, metrics) in &stats.stream_metrics {
            if metrics.fps < 15.0 {
                recommendations.push(format!("Stream {} has low FPS ({}). Consider reducing resolution or bitrate", stream_id, metrics.fps));
            }
            
            if metrics.frames_dropped > 0 {
                let drop_rate = metrics.frames_dropped as f64 / (metrics.frames_encoded + metrics.frames_dropped) as f64;
                if drop_rate > 0.05 { // 5% drop rate
                    recommendations.push(format!("Stream {} has high frame drop rate ({:.1}%). Check network connectivity", stream_id, drop_rate * 100.0));
                }
            }
        }

        // General recommendations
        if stats.active_streams >= config.resource_limits.max_concurrent_streams {
            recommendations.push("Maximum concurrent streams reached. Consider upgrading hardware or load balancing".to_string());
        }

        if stats.total_bitrate >= config.resource_limits.max_total_bitrate {
            recommendations.push("Maximum total bitrate reached. Consider reducing individual stream bitrates".to_string());
        }

        recommendations
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceUsage {
    pub cpu_usage: f64,
    pub cpu_limit: f64,
    pub memory_usage: u64,
    pub memory_limit: u64,
    pub disk_usage: u64,
    pub disk_limit: u64,
    pub concurrent_streams: u32,
    pub stream_limit: u32,
    pub total_bitrate: u64,
    pub bitrate_limit: u64,
}

impl ResourceUsage {
    pub fn cpu_usage_percent(&self) -> f64 {
        (self.cpu_usage / self.cpu_limit) * 100.0
    }

    pub fn memory_usage_percent(&self) -> f64 {
        if self.memory_limit > 0 {
            (self.memory_usage as f64 / self.memory_limit as f64) * 100.0
        } else {
            0.0
        }
    }

    pub fn disk_usage_percent(&self) -> f64 {
        if self.disk_limit > 0 {
            (self.disk_usage as f64 / self.disk_limit as f64) * 100.0
        } else {
            0.0
        }
    }

    pub fn stream_usage_percent(&self) -> f64 {
        if self.stream_limit > 0 {
            (self.concurrent_streams as f64 / self.stream_limit as f64) * 100.0
        } else {
            0.0
        }
    }

    pub fn bitrate_usage_percent(&self) -> f64 {
        if self.bitrate_limit > 0 {
            (self.total_bitrate as f64 / self.bitrate_limit as f64) * 100.0
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resource_usage_calculation() {
        let usage = ResourceUsage {
            cpu_usage: 40.0,
            cpu_limit: 80.0,
            memory_usage: 4 * 1024 * 1024 * 1024,
            memory_limit: 8 * 1024 * 1024 * 1024,
            disk_usage: 50 * 1024 * 1024 * 1024,
            disk_limit: 100 * 1024 * 1024 * 1024,
            concurrent_streams: 5,
            stream_limit: 10,
            total_bitrate: 50 * 1024 * 1024,
            bitrate_limit: 100 * 1024 * 1024,
        };

        assert_eq!(usage.cpu_usage_percent(), 50.0);
        assert_eq!(usage.memory_usage_percent(), 50.0);
        assert_eq!(usage.disk_usage_percent(), 50.0);
        assert_eq!(usage.stream_usage_percent(), 50.0);
        assert_eq!(usage.bitrate_usage_percent(), 50.0);
    }

    #[test]
    fn test_default_configs() {
        let config = PerformanceConfig::default();
        assert!(config.monitoring_enabled);
        assert!(config.limits_enabled);
        assert!(config.optimization_enabled);

        let limits = ResourceLimits::default();
        assert_eq!(limits.max_cpu_usage, 80.0);
        assert_eq!(limits.max_concurrent_streams, 10);

        let thresholds = AlertThresholds::default();
        assert_eq!(thresholds.cpu_warning, 70.0);
        assert_eq!(thresholds.cpu_critical, 90.0);
    }

    #[tokio::test]
    async fn test_performance_manager_creation() {
        let config = PerformanceConfig::default();
        let manager = PerformanceManager::new(config).unwrap();
        
        let stats = manager.get_stats().await;
        assert_eq!(stats.total_streams, 0);
        assert_eq!(stats.active_streams, 0);
    }
}
