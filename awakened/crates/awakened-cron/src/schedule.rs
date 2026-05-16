use chrono::{DateTime, Local};
use cron::Schedule as CronSchedule;
use serde::{Deserialize, Serialize};
use std::str::FromStr;

use crate::error::CronError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Schedule {
    pub cron_expression: String,
    #[serde(skip)]
    parsed: Option<CronSchedule>,
}

impl Schedule {
    pub fn new(cron_expression: impl Into<String>) -> Result<Self, CronError> {
        let expr = cron_expression.into();
        let normalized = Self::normalize_expression(&expr);
        let parsed = CronSchedule::from_str(&normalized)
            .map_err(|e| CronError::InvalidSchedule(format!("Invalid cron expression: {}", e)))?;
        Ok(Self {
            cron_expression: expr,
            parsed: Some(parsed),
        })
    }

    fn normalize_expression(expr: &str) -> String {
        match expr.trim() {
            "@hourly" => "0 * * * * *".to_string(),
            "@daily" | "@midnight" => "0 0 * * * *".to_string(),
            "@weekly" => "0 0 * * 7 *".to_string(),
            "@monthly" => "0 0 1 * * *".to_string(),
            "@yearly" | "@annually" => "0 0 1 1 * *".to_string(),
            other => {
                let parts: Vec<&str> = other.split_whitespace().collect();
                if parts.len() == 5 {
                    format!("0 {}", other)
                } else {
                    other.to_string()
                }
            }
        }
    }

    pub fn next_run(&self, after: Option<DateTime<Local>>) -> Option<DateTime<Local>> {
        let parsed = match &self.parsed {
            Some(p) => p,
            None => {
                if let Ok(s) = Self::new(&self.cron_expression) {
                    return s.next_run(after);
                }
                return None;
            }
        };

        let after_time = after.unwrap_or_else(Local::now);
        let utc_time: chrono::DateTime<chrono::Utc> = after_time.into();
        parsed
            .after(&utc_time)
            .next()
            .map(|dt| DateTime::<Local>::from(dt))
    }

    pub fn is_valid(&self) -> bool {
        self.parsed.is_some()
            || CronSchedule::from_str(&Self::normalize_expression(&self.cron_expression)).is_ok()
    }

    pub fn display_next_n(&self, n: usize, after: Option<DateTime<Local>>) -> Vec<DateTime<Local>> {
        let mut results = Vec::with_capacity(n);
        let mut current = after;

        for _ in 0..n {
            if let Some(next) = self.next_run(current) {
                current = Some(next);
                results.push(next);
            } else {
                break;
            }
        }

        results
    }
}

impl PartialEq for Schedule {
    fn eq(&self, other: &Self) -> bool {
        self.cron_expression == other.cron_expression
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_cron_expression() {
        let schedule = Schedule::new("0 0 * * * *").unwrap();
        assert!(schedule.is_valid());
        assert_eq!(schedule.cron_expression, "0 0 * * * *");
    }

    #[test]
    fn test_valid_5_field_cron() {
        let schedule = Schedule::new("0 * * * *").unwrap();
        assert!(schedule.is_valid());
    }

    #[test]
    fn test_invalid_cron_expression() {
        let result = Schedule::new("99 99 * * * *");
        assert!(result.is_err());
    }

    #[test]
    fn test_hourly_shortcut() {
        let schedule = Schedule::new("@hourly").unwrap();
        assert!(schedule.is_valid());
        let next_runs = schedule.display_next_n(3, None);
        assert_eq!(next_runs.len(), 3);
    }

    #[test]
    fn test_daily_shortcut() {
        let schedule = Schedule::new("@daily").unwrap();
        assert!(schedule.is_valid());
    }

    #[test]
    fn test_weekly_shortcut() {
        let schedule = Schedule::new("@weekly").unwrap();
        assert!(schedule.is_valid());
    }

    #[test]
    fn test_next_run_returns_some() {
        let schedule = Schedule::new("0 * * * * *").unwrap();
        let next = schedule.next_run(None);
        assert!(next.is_some());
    }

    #[test]
    fn test_display_next_n() {
        let schedule = Schedule::new("0 * * * * *").unwrap();
        let runs = schedule.display_next_n(5, None);
        assert_eq!(runs.len(), 5);
        for i in 1..runs.len() {
            assert!(runs[i] > runs[i - 1]);
        }
    }

    #[test]
    fn test_serialization() {
        let schedule = Schedule::new("30 8 * * 1 *").unwrap();
        let json = serde_json::to_string(&schedule).unwrap();
        let restored: Schedule = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.cron_expression, "30 8 * * 1 *");
        assert!(restored.is_valid());
    }

    #[test]
    fn test_garbage_expression() {
        let result = Schedule::new("not a cron");
        assert!(result.is_err());
    }
}
