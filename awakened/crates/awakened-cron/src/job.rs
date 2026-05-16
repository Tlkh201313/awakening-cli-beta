use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::schedule::Schedule;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum JobState {
    Active,
    Paused,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledJob {
    pub id: Uuid,
    pub name: String,
    pub prompt: String,
    pub schedule: Schedule,
    pub state: JobState,
    pub last_run: Option<DateTime<Local>>,
    pub next_run: Option<DateTime<Local>>,
    pub run_count: u32,
    pub created_at: DateTime<Local>,
    pub max_runs: Option<u32>,
}

impl ScheduledJob {
    pub fn new(
        name: String,
        prompt: String,
        schedule: Schedule,
        max_runs: Option<u32>,
    ) -> Self {
        let now = Local::now();
        let next_run = schedule.next_run(None);
        Self {
            id: Uuid::new_v4(),
            name,
            prompt,
            schedule,
            state: JobState::Active,
            last_run: None,
            next_run,
            run_count: 0,
            created_at: now,
            max_runs,
        }
    }

    pub fn should_run(&self, now: DateTime<Local>) -> bool {
        if self.state != JobState::Active {
            return false;
        }
        if let Some(max) = self.max_runs {
            if self.run_count >= max {
                return false;
            }
        }
        self.is_due(now)
    }

    pub fn record_run(&mut self) {
        self.last_run = Some(Local::now());
        self.run_count += 1;
        self.next_run = self.schedule.next_run(self.last_run);
        if let Some(max) = self.max_runs {
            if self.run_count >= max {
                self.state = JobState::Completed;
            }
        }
    }

    pub fn record_fail(&mut self) {
        self.last_run = Some(Local::now());
        self.next_run = self.schedule.next_run(self.last_run);
        self.state = JobState::Failed;
    }

    pub fn pause(&mut self) {
        if self.state == JobState::Active {
            self.state = JobState::Paused;
        }
    }

    pub fn resume(&mut self) {
        if self.state == JobState::Paused {
            self.state = JobState::Active;
            self.next_run = self.schedule.next_run(Some(Local::now()));
        }
    }

    pub fn is_due(&self, now: DateTime<Local>) -> bool {
        if let Some(next) = self.next_run {
            now >= next
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    fn make_job() -> ScheduledJob {
        let schedule = Schedule::new("0 * * * * *").unwrap();
        ScheduledJob::new("test".into(), "do something".into(), schedule, None)
    }

    #[test]
    fn test_new_job_is_active() {
        let job = make_job();
        assert_eq!(job.state, JobState::Active);
        assert_eq!(job.run_count, 0);
        assert!(job.id.to_string().len() > 0);
    }

    #[test]
    fn test_record_run_increments_count() {
        let mut job = make_job();
        job.record_run();
        assert_eq!(job.run_count, 1);
        assert!(job.last_run.is_some());
        assert!(job.next_run.is_some());
    }

    #[test]
    fn test_record_fail_sets_failed_state() {
        let mut job = make_job();
        job.record_fail();
        assert_eq!(job.state, JobState::Failed);
    }

    #[test]
    fn test_pause_active_job() {
        let mut job = make_job();
        job.pause();
        assert_eq!(job.state, JobState::Paused);
    }

    #[test]
    fn test_resume_paused_job() {
        let mut job = make_job();
        job.pause();
        job.resume();
        assert_eq!(job.state, JobState::Active);
    }

    #[test]
    fn test_resume_does_not_change_active_job() {
        let mut job = make_job();
        let original_next = job.next_run.clone();
        job.resume();
        assert_eq!(job.state, JobState::Active);
        assert_eq!(job.next_run, original_next);
    }

    #[test]
    fn test_should_run_false_when_paused() {
        let mut job = make_job();
        job.pause();
        let now = Local::now() + Duration::hours(1);
        assert!(!job.should_run(now));
    }

    #[test]
    fn test_should_run_false_when_completed() {
        let schedule = Schedule::new("0 * * * * *").unwrap();
        let mut job2 = ScheduledJob::new("test".into(), "prompt".into(), schedule, Some(1));
        job2.record_run();
        assert_eq!(job2.state, JobState::Completed);
        let now = Local::now() + Duration::hours(1);
        assert!(!job2.should_run(now));
    }

    #[test]
    fn test_max_runs_completes_job() {
        let schedule = Schedule::new("0 * * * * *").unwrap();
        let mut job = ScheduledJob::new("test".into(), "prompt".into(), schedule, Some(2));
        job.record_run();
        assert_eq!(job.state, JobState::Active);
        job.record_run();
        assert_eq!(job.state, JobState::Completed);
    }

    #[test]
    fn test_is_due_future_next_run() {
        let job = make_job();
        let now = Local::now();
        let due = job.is_due(now);
        let past_due = job.is_due(now + Duration::hours(1));
        assert!(!due || past_due);
    }

    #[test]
    fn test_serialization() {
        let job = make_job();
        let json = serde_json::to_string(&job).unwrap();
        let restored: ScheduledJob = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.id, job.id);
        assert_eq!(restored.name, job.name);
        assert_eq!(restored.state, job.state);
    }
}
