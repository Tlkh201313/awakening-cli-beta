use serde::{Deserialize, Serialize};
use std::time::Instant;
use tracing::debug;

#[derive(Debug, Clone)]
pub struct MemorySample {
    pub elapsed_secs: f64,
    pub memory_mb: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LeakStatus {
    Ok,
    Warning {
        current_mb: f64,
        growth_rate: f64,
        action: String,
    },
    Critical {
        current_mb: f64,
        max_mb: f64,
        action: String,
    },
}

pub struct LeakGuard {
    pub baseline_memory_mb: f64,
    pub max_memory_mb: f64,
    pub check_interval_secs: u64,
    pub last_check: Option<Instant>,
    pub growth_rate_mb_per_hour: f64,
    pub samples: Vec<MemorySample>,
}

impl LeakGuard {
    pub fn new(max_memory_mb: f64) -> Self {
        debug!(
            "LeakGuard initialized with max memory: {:.1}MB",
            max_memory_mb
        );
        LeakGuard {
            baseline_memory_mb: 0.0,
            max_memory_mb,
            check_interval_secs: 30,
            last_check: None,
            growth_rate_mb_per_hour: 0.0,
            samples: Vec::with_capacity(100),
        }
    }

    pub fn set_baseline(&mut self, memory_mb: f64) {
        self.baseline_memory_mb = memory_mb;
        debug!("LeakGuard baseline set to {:.1}MB", memory_mb);
    }

    pub fn check(&mut self, current_memory_mb: f64) -> LeakStatus {
        let now = Instant::now();

        let elapsed_secs = if let Some(last_check) = self.last_check {
            now.duration_since(last_check).as_secs_f64()
        } else {
            0.0
        };

        self.samples.push(MemorySample {
            elapsed_secs,
            memory_mb: current_memory_mb,
        });

        if self.samples.len() > 100 {
            self.samples.remove(0);
        }

        self.growth_rate_mb_per_hour = self.calculate_growth_rate();

        if let Some(last_check) = self.last_check {
            if now.duration_since(last_check).as_secs() < self.check_interval_secs {
                debug!("Skipping leak check (interval not elapsed)");
                return LeakStatus::Ok;
            }
        }
        self.last_check = Some(now);

        if current_memory_mb > self.max_memory_mb {
            debug!(
                "LeakGuard CRITICAL: {:.1}MB exceeds max {:.1}MB",
                current_memory_mb, self.max_memory_mb
            );
            return LeakStatus::Critical {
                current_mb: current_memory_mb,
                max_mb: self.max_memory_mb,
                action: "Immediate memory cleanup required. Consider restarting the process."
                    .to_string(),
            };
        }

        if self.growth_rate_mb_per_hour > 50.0 {
            debug!(
                "LeakGuard WARNING: growth rate {:.1}MB/hr exceeds threshold",
                self.growth_rate_mb_per_hour
            );
            return LeakStatus::Warning {
                current_mb: current_memory_mb,
                growth_rate: self.growth_rate_mb_per_hour,
                action: "Memory growth detected. Monitor closely and investigate potential leaks."
                    .to_string(),
            };
        }

        debug!(
            "LeakGuard OK: {:.1}MB (growth: {:.1}MB/hr)",
            current_memory_mb, self.growth_rate_mb_per_hour
        );
        LeakStatus::Ok
    }

    fn calculate_growth_rate(&self) -> f64 {
        if self.samples.len() < 2 {
            return 0.0;
        }

        let first = &self.samples[0];
        let last = self.samples.last().unwrap();

        let elapsed_secs = last.elapsed_secs - first.elapsed_secs;

        if elapsed_secs < 1.0 {
            return 0.0;
        }

        let memory_diff = last.memory_mb - first.memory_mb;
        let growth_rate_per_hour = (memory_diff / elapsed_secs) * 3600.0;

        growth_rate_per_hour.max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_ok_under_limit() {
        let mut guard = LeakGuard::new(500.0);
        guard.set_baseline(100.0);
        let status = guard.check(150.0);
        assert!(matches!(status, LeakStatus::Ok));
    }

    #[test]
    fn test_critical_exceeds_max() {
        let mut guard = LeakGuard::new(500.0);
        guard.set_baseline(100.0);
        guard.last_check = Some(Instant::now() - Duration::from_secs(60));
        let status = guard.check(600.0);
        assert!(matches!(status, LeakStatus::Critical { .. }));
    }

    #[test]
    fn test_baseline_set() {
        let mut guard = LeakGuard::new(500.0);
        assert_eq!(guard.baseline_memory_mb, 0.0);
        guard.set_baseline(100.0);
        assert_eq!(guard.baseline_memory_mb, 100.0);
    }

    #[test]
    fn test_growth_rate_warning() {
        let mut guard = LeakGuard::new(1000.0);
        guard.set_baseline(100.0);
        guard.check(100.0);
        guard.last_check = Some(Instant::now() - Duration::from_secs(60));
        let status = guard.check(200.0);
        assert!(matches!(status, LeakStatus::Warning { .. }));
    }

    #[test]
    fn test_interval_skips_check() {
        let mut guard = LeakGuard::new(500.0);
        guard.set_baseline(100.0);
        guard.last_check = Some(Instant::now());
        let status = guard.check(450.0);
        assert!(matches!(status, LeakStatus::Ok));
    }

    #[test]
    fn test_samples_capped_at_100() {
        let mut guard = LeakGuard::new(10000.0);
        guard.set_baseline(100.0);
        for i in 0..110 {
            guard.last_check = Some(Instant::now() - Duration::from_secs(60));
            guard.check(100.0 + i as f64);
        }
        assert_eq!(guard.samples.len(), 100);
    }

    #[test]
    fn test_growth_rate_zero_with_few_samples() {
        let mut guard = LeakGuard::new(1000.0);
        guard.set_baseline(100.0);
        let rate = guard.calculate_growth_rate();
        assert_eq!(rate, 0.0);
    }
}
