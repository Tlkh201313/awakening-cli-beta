use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use sysinfo::System;
use tracing::debug;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceSnapshot {
    pub cpu_percent: f32,
    pub memory_used_gb: f64,
    pub memory_total_gb: f64,
    pub memory_percent: f32,
    pub gpu_percent: Option<f32>,
    pub gpu_memory_used_gb: Option<f64>,
    pub gpu_memory_total_gb: Option<f64>,
    pub awakened_process_memory_mb: f64,
}

pub struct ResourceMonitor {
    snapshot_cache: Mutex<Option<(ResourceSnapshot, Instant)>>,
    cache_ttl_secs: u64,
}

impl ResourceMonitor {
    pub fn new(cache_ttl_secs: u64) -> Self {
        debug!("ResourceMonitor initialized with TTL: {}s", cache_ttl_secs);
        ResourceMonitor {
            snapshot_cache: Mutex::new(None),
            cache_ttl_secs,
        }
    }

    pub fn snapshot(&self) -> ResourceSnapshot {
        let cache_ttl = Duration::from_secs(self.cache_ttl_secs);

        if let Ok(mut cache) = self.snapshot_cache.lock() {
            if let Some((ref snapshot, timestamp)) = *cache {
                if timestamp.elapsed() < cache_ttl {
                    debug!("Returning cached resource snapshot");
                    return snapshot.clone();
                }
            }

            let snapshot = self.collect_snapshot();
            *cache = Some((snapshot.clone(), Instant::now()));
            debug!("Collected new resource snapshot");
            snapshot
        } else {
            debug!("Failed to acquire cache lock, collecting fresh snapshot");
            self.collect_snapshot()
        }
    }

    fn collect_snapshot(&self) -> ResourceSnapshot {
        let mut system = System::new_all();
        system.refresh_all();

        let cpu_percent = system.global_cpu_usage();
        let memory_total_gb = system.total_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
        let memory_used_gb = system.used_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
        let memory_percent = if memory_total_gb > 0.0 {
            ((memory_used_gb / memory_total_gb) * 100.0) as f32
        } else {
            0.0
        };

        let awakened_process_memory_mb = self.get_current_process_memory_mb(&mut system);

        let (gpu_percent, gpu_memory_used_gb, gpu_memory_total_gb) = self.get_gpu_metrics();

        ResourceSnapshot {
            cpu_percent,
            memory_used_gb,
            memory_total_gb,
            memory_percent,
            gpu_percent,
            gpu_memory_used_gb,
            gpu_memory_total_gb,
            awakened_process_memory_mb,
        }
    }

    fn get_current_process_memory_mb(&self, system: &mut System) -> f64 {
        if let Ok(pid) = sysinfo::get_current_pid() {
            if let Some(process) = system.process(pid) {
                return process.memory() as f64 / (1024.0 * 1024.0);
            }
        }
        debug!("Could not get current process memory");
        0.0
    }

    fn get_gpu_metrics(&self) -> (Option<f32>, Option<f64>, Option<f64>) {
        if cfg!(target_os = "windows") || cfg!(target_os = "linux") {
            if let Ok(output) = std::process::Command::new("nvidia-smi")
                .args([
                    "--query-gpu=utilization.gpu,memory.used,memory.total",
                    "--format=csv,noheader,nounits",
                ])
                .output()
            {
                if output.status.success() {
                    let output_str = String::from_utf8_lossy(&output.stdout);
                    let parts: Vec<&str> = output_str
                        .lines()
                        .next()
                        .unwrap_or("")
                        .split(',')
                        .map(|s| s.trim())
                        .collect();

                    if parts.len() >= 3 {
                        let gpu_percent = parts[0].parse::<f32>().ok();
                        let gpu_memory_used_gb =
                            parts[1].parse::<f64>().ok().map(|mb| mb / 1024.0);
                        let gpu_memory_total_gb =
                            parts[2].parse::<f64>().ok().map(|mb| mb / 1024.0);

                        return (gpu_percent, gpu_memory_used_gb, gpu_memory_total_gb);
                    }
                }
            }
        }

        (None, None, None)
    }
}

impl Default for ResourceMonitor {
    fn default() -> Self {
        Self::new(5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_monitor_snapshot() {
        let monitor = ResourceMonitor::new(5);
        let snapshot = monitor.snapshot();
        assert!(snapshot.cpu_percent >= 0.0);
        assert!(snapshot.memory_total_gb > 0.0);
        assert!(snapshot.memory_used_gb >= 0.0);
        assert!(snapshot.awakened_process_memory_mb >= 0.0);
    }

    #[test]
    fn test_monitor_caching() {
        let monitor = ResourceMonitor::new(60);
        let snap1 = monitor.snapshot();
        let snap2 = monitor.snapshot();
        assert_eq!(snap1.cpu_percent, snap2.cpu_percent);
        assert_eq!(snap1.memory_total_gb, snap2.memory_total_gb);
    }

    #[test]
    fn test_monitor_default() {
        let monitor = ResourceMonitor::default();
        let snapshot = monitor.snapshot();
        assert!(snapshot.cpu_percent >= 0.0);
    }

    #[test]
    fn test_snapshot_values_reasonable() {
        let monitor = ResourceMonitor::new(5);
        let snapshot = monitor.snapshot();
        assert!(snapshot.cpu_percent <= 100.0);
        assert!(snapshot.memory_percent <= 100.0);
        assert!(snapshot.memory_percent >= 0.0);
    }
}
