use std::time::{Duration, Instant};
use std::sync::Arc;
use tokio::sync::RwLock;
use log::{debug, info, warn, error};
use crate::error::{AppError, Result};
use crate::mediakit::{MediaKitClient, MediaKitConfig, MediaKitManager};

#[derive(Debug, Clone)]
pub struct HealthStatus {
    pub is_healthy: bool,
    pub last_check: Instant,
    pub consecutive_failures: u32,
    pub last_error: Option<String>,
    pub response_time: Option<Duration>,
    pub uptime_percentage: f64,
}

impl Default for HealthStatus {
    fn default() -> Self {
        Self {
            is_healthy: false,
            last_check: Instant::now(),
            consecutive_failures: 0,
            last_error: None,
            response_time: None,
            uptime_percentage: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HealthConfig {
    pub check_interval: Duration,
    pub timeout: Duration,
    pub max_consecutive_failures: u32,
    pub recovery_timeout: Duration,
    pub enable_auto_recovery: bool,
    pub health_check_endpoints: Vec<String>,
}

impl Default for HealthConfig {
    fn default() -> Self {
        Self {
            check_interval: Duration::from_secs(30),
            timeout: Duration::from_secs(10),
            max_consecutive_failures: 3,
            recovery_timeout: Duration::from_secs(60),
            enable_auto_recovery: true,
            health_check_endpoints: vec![
                "/v2/config/global/get".to_string(),
                "/v3/paths/get".to_string(),
            ],
        }
    }
}

pub struct HealthMonitor {
    client: MediaKitClient,
    config: MediaKitConfig,
    manager: Arc<MediaKitManager>,
    health_config: HealthConfig,
    status: Arc<RwLock<HealthStatus>>,
    is_running: Arc<RwLock<bool>>,
    stats: Arc<RwLock<HealthStats>>,
}

#[derive(Debug, Clone, Default)]
pub struct HealthStats {
    pub total_checks: u64,
    pub successful_checks: u64,
    pub failed_checks: u64,
    pub total_response_time: Duration,
    pub min_response_time: Option<Duration>,
    pub max_response_time: Option<Duration>,
    pub recovery_count: u64,
    pub last_recovery: Option<Instant>,
}

impl HealthMonitor {
    pub fn new(
        client: MediaKitClient,
        config: MediaKitConfig,
        manager: Arc<MediaKitManager>,
        health_config: HealthConfig,
    ) -> Self {
        Self {
            client,
            config,
            manager,
            health_config,
            status: Arc::new(RwLock::new(HealthStatus::default())),
            is_running: Arc::new(RwLock::new(false)),
            stats: Arc::new(RwLock::new(HealthStats::default())),
        }
    }

    /// Start the health monitoring
    pub async fn start(&self) -> Result<()> {
        let mut is_running = self.is_running.write().await;
        
        if *is_running {
            warn!("Health monitor is already running");
            return Ok(());
        }

        *is_running = true;
        drop(is_running);

        info!("Starting MediaKit health monitor");

        let client = self.client.clone();
        let health_config = self.health_config.clone();
        let status = self.status.clone();
        let is_running = self.is_running.clone();
        let stats = self.stats.clone();
        let manager = self.manager.clone();

        tokio::spawn(async move {
            let mut interval = tokio::time::interval(health_config.check_interval);
            
            loop {
                interval.tick().await;
                
                // Check if we should continue running
                {
                    let running = is_running.read().await;
                    if !*running {
                        info!("Health monitor stopped");
                        break;
                    }
                }

                // Perform health check
                let check_result = Self::perform_health_check(&client, &health_config).await;
                
                // Update status and stats
                {
                    let mut status_guard = status.write().await;
                    let mut stats_guard = stats.write().await;
                    
                    stats_guard.total_checks += 1;
                    
                    match check_result {
                        Ok(response_time) => {
                            status_guard.is_healthy = true;
                            status_guard.consecutive_failures = 0;
                            status_guard.last_error = None;
                            status_guard.response_time = Some(response_time);
                            status_guard.last_check = Instant::now();
                            
                            stats_guard.successful_checks += 1;
                            stats_guard.total_response_time += response_time;
                            
                            // Update min/max response times
                            match (stats_guard.min_response_time, stats_guard.max_response_time) {
                                (None, None) => {
                                    stats_guard.min_response_time = Some(response_time);
                                    stats_guard.max_response_time = Some(response_time);
                                }
                                (Some(min), Some(max)) => {
                                    stats_guard.min_response_time = Some(min.min(response_time));
                                    stats_guard.max_response_time = Some(max.max(response_time));
                                }
                                _ => {}
                            }
                            
                            debug!("Health check passed in {:?}", response_time);
                        }
                        Err(e) => {
                            status_guard.is_healthy = false;
                            status_guard.consecutive_failures += 1;
                            status_guard.last_error = Some(e.to_string());
                            status_guard.last_check = Instant::now();
                            
                            stats_guard.failed_checks += 1;
                            
                            warn!("Health check failed: {}", e);
                            
                            // Check if we need to attempt recovery
                            if health_config.enable_auto_recovery &&
                               status_guard.consecutive_failures >= health_config.max_consecutive_failures {
                                
                                info!("Attempting automatic recovery due to {} consecutive failures", 
                                      status_guard.consecutive_failures);
                                
                                if let Err(recovery_error) = Self::attempt_recovery(&manager).await {
                                    error!("Auto-recovery failed: {}", recovery_error);
                                } else {
                                    stats_guard.recovery_count += 1;
                                    stats_guard.last_recovery = Some(Instant::now());
                                }
                            }
                        }
                    }
                    
                    // Calculate uptime percentage
                    if stats_guard.total_checks > 0 {
                        status_guard.uptime_percentage = 
                            (stats_guard.successful_checks as f64 / stats_guard.total_checks as f64) * 100.0;
                    }
                }
            }
        });

        Ok(())
    }

    /// Stop the health monitoring
    pub async fn stop(&self) -> Result<()> {
        let mut is_running = self.is_running.write().await;
        *is_running = false;
        info!("Health monitor stop requested");
        Ok(())
    }

    /// Get current health status
    pub async fn get_status(&self) -> HealthStatus {
        self.status.read().await.clone()
    }

    /// Get health statistics
    pub async fn get_stats(&self) -> HealthStats {
        self.stats.read().await.clone()
    }

    /// Perform a single health check
    async fn perform_health_check(
        client: &MediaKitClient,
        config: &HealthConfig,
    ) -> Result<Duration> {
        let start_time = Instant::now();

        // Try each endpoint until one succeeds
        for endpoint in &config.health_check_endpoints {
            let url = format!("{}{}", client.base_url(), endpoint);
            debug!("Checking health endpoint: {}", url);

            let check_result = tokio::time::timeout(
                config.timeout,
                client.make_request(endpoint)
            ).await;

            match check_result {
                Ok(Ok(_)) => {
                    let response_time = start_time.elapsed();
                    debug!("Health check successful for endpoint: {}", endpoint);
                    return Ok(response_time);
                }
                Ok(Err(e)) => {
                    debug!("Health check failed for endpoint {}: {}", endpoint, e);
                    continue;
                }
                Err(_) => {
                    debug!("Health check timeout for endpoint: {}", endpoint);
                    continue;
                }
            }
        }

        Err(AppError::NetworkError("All health check endpoints failed".to_string()))
    }

    /// Attempt to recover from a failure
    async fn attempt_recovery(manager: &MediaKitManager) -> Result<()> {
        info!("Starting MediaKit recovery process");

        // First, try to get current status
        let current_status = manager.check_status().await?;
        
        if current_status.is_running {
            info!("MediaKit is actually running, health check may be false positive");
            return Ok(());
        }

        // Try to restart MediaKit
        info!("Attempting to restart MediaKit");
        manager.restart().await?;

        // Wait for recovery
        tokio::time::sleep(Duration::from_secs(10)).await;

        // Verify recovery
        let new_status = manager.check_status().await?;
        if new_status.is_running {
            info!("MediaKit recovery successful");
            Ok(())
        } else {
            Err(AppError::ProcessError("MediaKit recovery failed - service still not running".to_string()))
        }
    }

    /// Force a health check
    pub async fn force_check(&self) -> Result<Duration> {
        info!("Forcing health check");
        let result = Self::perform_health_check(&self.client, &self.health_config).await?;
        
        // Update status
        {
            let mut status = self.status.write().await;
            let mut stats = self.stats.write().await;
            
            status.last_check = Instant::now();
            stats.total_checks += 1;
            
            match result {
                Ok(response_time) => {
                    status.is_healthy = true;
                    status.consecutive_failures = 0;
                    status.last_error = None;
                    status.response_time = Some(response_time);
                    
                    stats.successful_checks += 1;
                }
                Err(ref e) => {
                    status.is_healthy = false;
                    status.consecutive_failures += 1;
                    status.last_error = Some(e.to_string());
                    
                    stats.failed_checks += 1;
                }
            }
        }
        
        Ok(result)
    }

    /// Reset health statistics
    pub async fn reset_stats(&self) {
        let mut stats = self.stats.write().await;
        *stats = HealthStats::default();
        info!("Health statistics reset");
    }

    /// Get detailed health report
    pub async fn get_health_report(&self) -> HealthReport {
        let status = self.get_status().await;
        let stats = self.get_stats().await;
        
        let average_response_time = if stats.successful_checks > 0 {
            Some(stats.total_response_time / stats.successful_checks as u32)
        } else {
            None
        };

        HealthReport {
            status,
            stats,
            average_response_time,
            config: self.health_config.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct HealthReport {
    pub status: HealthStatus,
    pub stats: HealthStats,
    pub average_response_time: Option<Duration>,
    pub config: HealthConfig,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mediakit::config::MediaKitConfig;

    #[tokio::test]
    async fn test_health_monitor_creation() {
        let config = MediaKitConfig::default();
        let client = MediaKitClient::new("http://localhost:8889");
        let manager = Arc::new(MediaKitManager::new(config.clone()));
        let health_config = HealthConfig::default();
        
        let monitor = HealthMonitor::new(client, config, manager, health_config);
        
        // Test that monitor is created successfully
        let status = monitor.get_status().await;
        assert!(!status.is_healthy);
        assert_eq!(status.consecutive_failures, 0);
    }

    #[tokio::test]
    async fn test_health_stats() {
        let config = MediaKitConfig::default();
        let client = MediaKitClient::new("http://localhost:8889");
        let manager = Arc::new(MediaKitManager::new(config.clone()));
        let health_config = HealthConfig::default();
        
        let monitor = HealthMonitor::new(client, config, manager, health_config);
        
        let stats = monitor.get_stats().await;
        assert_eq!(stats.total_checks, 0);
        assert_eq!(stats.successful_checks, 0);
        assert_eq!(stats.failed_checks, 0);
        assert_eq!(stats.recovery_count, 0);
    }

    #[test]
    fn test_health_config_default() {
        let config = HealthConfig::default();
        assert_eq!(config.check_interval, Duration::from_secs(30));
        assert_eq!(config.timeout, Duration::from_secs(10));
        assert_eq!(config.max_consecutive_failures, 3);
        assert!(config.enable_auto_recovery);
        assert_eq!(config.health_check_endpoints.len(), 2);
    }

    #[test]
    fn test_health_status_default() {
        let status = HealthStatus::default();
        assert!(!status.is_healthy);
        assert_eq!(status.consecutive_failures, 0);
        assert!(status.last_error.is_none());
        assert!(status.response_time.is_none());
        assert_eq!(status.uptime_percentage, 0.0);
    }
}
