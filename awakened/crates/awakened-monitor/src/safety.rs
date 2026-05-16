use serde::{Deserialize, Serialize};
use tracing::debug;

use crate::resource::ResourceSnapshot;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafetyLimits {
    pub max_cpu_percent: f32,
    pub max_memory_percent: f32,
    pub max_gpu_percent: f32,
    pub max_gpu_memory_percent: f32,
    pub min_free_ram_gb: f64,
    pub min_free_vram_gb: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SafetyStatus {
    Safe,
    Warning {
        cpu_percent: Option<f32>,
        memory_percent: Option<f32>,
        gpu_percent: Option<f32>,
    },
    Critical {
        reason: String,
        retry_after_secs: u64,
    },
}

impl Default for SafetyLimits {
    fn default() -> Self {
        SafetyLimits {
            max_cpu_percent: 85.0,
            max_memory_percent: 85.0,
            max_gpu_percent: 90.0,
            max_gpu_memory_percent: 90.0,
            min_free_ram_gb: 2.0,
            min_free_vram_gb: 0.5,
        }
    }
}

impl SafetyLimits {
    pub fn check(&self, snapshot: &ResourceSnapshot) -> SafetyStatus {
        let mut warnings: Vec<String> = Vec::new();
        let mut cpu_warning: Option<f32> = None;
        let mut memory_warning: Option<f32> = None;
        let mut gpu_warning: Option<f32> = None;

        if snapshot.cpu_percent > self.max_cpu_percent {
            warnings.push(format!(
                "CPU usage {:.1}% exceeds limit {:.1}%",
                snapshot.cpu_percent, self.max_cpu_percent
            ));
            cpu_warning = Some(snapshot.cpu_percent);
        }

        if snapshot.memory_percent > self.max_memory_percent {
            warnings.push(format!(
                "Memory usage {:.1}% exceeds limit {:.1}%",
                snapshot.memory_percent, self.max_memory_percent
            ));
            memory_warning = Some(snapshot.memory_percent);
        }

        let free_ram_gb = snapshot.memory_total_gb - snapshot.memory_used_gb;
        if free_ram_gb < self.min_free_ram_gb {
            warnings.push(format!(
                "Free RAM {:.2}GB below minimum {:.2}GB",
                free_ram_gb, self.min_free_ram_gb
            ));
            memory_warning = Some(snapshot.memory_percent);
        }

        if let Some(gpu_percent) = snapshot.gpu_percent {
            if gpu_percent > self.max_gpu_percent {
                warnings.push(format!(
                    "GPU usage {:.1}% exceeds limit {:.1}%",
                    gpu_percent, self.max_gpu_percent
                ));
                gpu_warning = Some(gpu_percent);
            }
        }

        if let (Some(gpu_mem_used), Some(gpu_mem_total)) =
            (snapshot.gpu_memory_used_gb, snapshot.gpu_memory_total_gb)
        {
            if gpu_mem_total > 0.0 {
                let gpu_mem_percent = ((gpu_mem_used / gpu_mem_total) * 100.0) as f32;
                if gpu_mem_percent > self.max_gpu_memory_percent {
                    warnings.push(format!(
                        "GPU memory usage {:.1}% exceeds limit {:.1}%",
                        gpu_mem_percent, self.max_gpu_memory_percent
                    ));
                    gpu_warning = Some(gpu_mem_percent);
                }

                let free_vram_gb = gpu_mem_total - gpu_mem_used;
                if free_vram_gb < self.min_free_vram_gb {
                    warnings.push(format!(
                        "Free VRAM {:.2}GB below minimum {:.2}GB",
                        free_vram_gb, self.min_free_vram_gb
                    ));
                    gpu_warning = Some(gpu_mem_percent);
                }
            }
        }

        if warnings.is_empty() {
            debug!("Safety check: all limits OK");
            SafetyStatus::Safe
        } else if warnings.iter().any(|w| {
            w.contains("below minimum") || (snapshot.gpu_percent.is_some_and(|g| g > 95.0))
        }) {
            let reason = warnings.join("; ");
            debug!("Safety check CRITICAL: {}", reason);
            SafetyStatus::Critical {
                reason,
                retry_after_secs: 30,
            }
        } else {
            debug!("Safety check WARNING: {}", warnings.join("; "));
            SafetyStatus::Warning {
                cpu_percent: cpu_warning,
                memory_percent: memory_warning,
                gpu_percent: gpu_warning,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_safe_under_limits() {
        let limits = SafetyLimits::default();
        let snapshot = ResourceSnapshot {
            cpu_percent: 50.0,
            memory_used_gb: 8.0,
            memory_total_gb: 16.0,
            memory_percent: 50.0,
            gpu_percent: None,
            gpu_memory_used_gb: None,
            gpu_memory_total_gb: None,
            awakened_process_memory_mb: 100.0,
        };
        assert!(matches!(limits.check(&snapshot), SafetyStatus::Safe));
    }

    #[test]
    fn test_warning_cpu_exceeded() {
        let limits = SafetyLimits::default();
        let snapshot = ResourceSnapshot {
            cpu_percent: 86.0,
            memory_used_gb: 8.0,
            memory_total_gb: 16.0,
            memory_percent: 50.0,
            gpu_percent: None,
            gpu_memory_used_gb: None,
            gpu_memory_total_gb: None,
            awakened_process_memory_mb: 100.0,
        };
        assert!(matches!(
            limits.check(&snapshot),
            SafetyStatus::Warning { .. }
        ));
    }

    #[test]
    fn test_warning_memory_exceeded() {
        let limits = SafetyLimits::default();
        let snapshot = ResourceSnapshot {
            cpu_percent: 30.0,
            memory_used_gb: 8.0,
            memory_total_gb: 16.0,
            memory_percent: 90.0,
            gpu_percent: None,
            gpu_memory_used_gb: None,
            gpu_memory_total_gb: None,
            awakened_process_memory_mb: 100.0,
        };
        assert!(matches!(
            limits.check(&snapshot),
            SafetyStatus::Warning { .. }
        ));
    }

    #[test]
    fn test_critical_low_ram() {
        let limits = SafetyLimits::default();
        let snapshot = ResourceSnapshot {
            cpu_percent: 30.0,
            memory_used_gb: 14.5,
            memory_total_gb: 16.0,
            memory_percent: 90.0,
            gpu_percent: None,
            gpu_memory_used_gb: None,
            gpu_memory_total_gb: None,
            awakened_process_memory_mb: 100.0,
        };
        assert!(matches!(
            limits.check(&snapshot),
            SafetyStatus::Critical { .. }
        ));
    }

    #[test]
    fn test_critical_high_gpu() {
        let limits = SafetyLimits::default();
        let snapshot = ResourceSnapshot {
            cpu_percent: 30.0,
            memory_used_gb: 8.0,
            memory_total_gb: 16.0,
            memory_percent: 50.0,
            gpu_percent: Some(96.0),
            gpu_memory_used_gb: None,
            gpu_memory_total_gb: None,
            awakened_process_memory_mb: 100.0,
        };
        assert!(matches!(
            limits.check(&snapshot),
            SafetyStatus::Critical { .. }
        ));
    }

    #[test]
    fn test_custom_limits_warning() {
        let limits = SafetyLimits {
            max_cpu_percent: 50.0,
            max_memory_percent: 60.0,
            ..SafetyLimits::default()
        };
        let snapshot = ResourceSnapshot {
            cpu_percent: 55.0,
            memory_used_gb: 8.0,
            memory_total_gb: 16.0,
            memory_percent: 50.0,
            gpu_percent: None,
            gpu_memory_used_gb: None,
            gpu_memory_total_gb: None,
            awakened_process_memory_mb: 100.0,
        };
        assert!(matches!(
            limits.check(&snapshot),
            SafetyStatus::Warning { .. }
        ));
    }

    #[test]
    fn test_custom_limits_critical_low_ram() {
        let limits = SafetyLimits {
            min_free_ram_gb: 4.0,
            ..SafetyLimits::default()
        };
        let snapshot = ResourceSnapshot {
            cpu_percent: 30.0,
            memory_used_gb: 13.0,
            memory_total_gb: 16.0,
            memory_percent: 81.0,
            gpu_percent: None,
            gpu_memory_used_gb: None,
            gpu_memory_total_gb: None,
            awakened_process_memory_mb: 100.0,
        };
        assert!(matches!(
            limits.check(&snapshot),
            SafetyStatus::Critical { .. }
        ));
    }

    #[test]
    fn test_gpu_memory_critical() {
        let limits = SafetyLimits::default();
        let snapshot = ResourceSnapshot {
            cpu_percent: 30.0,
            memory_used_gb: 8.0,
            memory_total_gb: 16.0,
            memory_percent: 50.0,
            gpu_percent: None,
            gpu_memory_used_gb: Some(11.7),
            gpu_memory_total_gb: Some(12.0),
            awakened_process_memory_mb: 100.0,
        };
        assert!(matches!(
            limits.check(&snapshot),
            SafetyStatus::Critical { .. }
        ));
    }
}
