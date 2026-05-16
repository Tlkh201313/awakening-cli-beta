use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::error::CronError;
use crate::job::{JobState, ScheduledJob};
use crate::schedule::Schedule;

#[derive(Debug, Serialize, Deserialize)]
struct PersistedJob {
    id: String,
    name: String,
    prompt: String,
    cron_expression: String,
    state: String,
    last_run: Option<String>,
    next_run: Option<String>,
    run_count: u32,
    created_at: String,
    max_runs: Option<u32>,
}

#[derive(Debug)]
pub struct JobScheduler {
    jobs: Arc<RwLock<HashMap<Uuid, ScheduledJob>>>,
    data_dir: PathBuf,
}

impl Clone for JobScheduler {
    fn clone(&self) -> Self {
        Self {
            jobs: Arc::clone(&self.jobs),
            data_dir: self.data_dir.clone(),
        }
    }
}

impl JobScheduler {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            jobs: Arc::new(RwLock::new(HashMap::new())),
            data_dir,
        }
    }

    pub async fn create(
        &self,
        name: String,
        prompt: String,
        cron_expr: String,
        max_runs: Option<u32>,
    ) -> Result<Uuid, CronError> {
        let schedule = Schedule::new(&cron_expr)?;
        let job = ScheduledJob::new(name, prompt, schedule, max_runs);
        let id = job.id;
        self.jobs.write().await.insert(id, job);
        tracing::info!(job_id = %id, "Created scheduled job");
        Ok(id)
    }

    pub async fn get(&self, id: &Uuid) -> Option<ScheduledJob> {
        self.jobs.read().await.get(id).cloned()
    }

    pub async fn delete(&self, id: &Uuid) -> Result<(), CronError> {
        let removed = self.jobs.write().await.remove(id);
        if removed.is_some() {
            tracing::info!(job_id = %id, "Deleted scheduled job");
            Ok(())
        } else {
            Err(CronError::JobNotFound(id.to_string()))
        }
    }

    pub async fn list(&self) -> Vec<ScheduledJob> {
        self.jobs.read().await.values().cloned().collect()
    }

    pub async fn list_active(&self) -> Vec<ScheduledJob> {
        self.jobs
            .read()
            .await
            .values()
            .filter(|j| j.state == JobState::Active)
            .cloned()
            .collect()
    }

    pub async fn pause(&self, id: &Uuid) -> Result<(), CronError> {
        let mut jobs = self.jobs.write().await;
        if let Some(job) = jobs.get_mut(id) {
            job.pause();
            tracing::info!(job_id = %id, "Paused scheduled job");
            Ok(())
        } else {
            Err(CronError::JobNotFound(id.to_string()))
        }
    }

    pub async fn resume(&self, id: &Uuid) -> Result<(), CronError> {
        let mut jobs = self.jobs.write().await;
        if let Some(job) = jobs.get_mut(id) {
            job.resume();
            tracing::info!(job_id = %id, "Resumed scheduled job");
            Ok(())
        } else {
            Err(CronError::JobNotFound(id.to_string()))
        }
    }

    pub async fn get_due_jobs(&self) -> Vec<ScheduledJob> {
        let now = Local::now();
        self.jobs
            .read()
            .await
            .values()
            .filter(|j| j.should_run(now))
            .cloned()
            .collect()
    }

    pub async fn save(&self) -> Result<(), CronError> {
        let jobs = self.jobs.read().await;
        let persisted: Vec<PersistedJob> = jobs
            .values()
            .map(|j| PersistedJob {
                id: j.id.to_string(),
                name: j.name.clone(),
                prompt: j.prompt.clone(),
                cron_expression: j.schedule.cron_expression.clone(),
                state: match j.state {
                    JobState::Active => "Active".into(),
                    JobState::Paused => "Paused".into(),
                    JobState::Completed => "Completed".into(),
                    JobState::Failed => "Failed".into(),
                },
                last_run: j.last_run.map(|dt| dt.to_rfc3339()),
                next_run: j.next_run.map(|dt| dt.to_rfc3339()),
                run_count: j.run_count,
                created_at: j.created_at.to_rfc3339(),
                max_runs: j.max_runs,
            })
            .collect();

        let json = serde_json::to_string_pretty(&persisted)
            .map_err(|e| CronError::SaveFailed(format!("Serialization error: {}", e)))?;

        std::fs::create_dir_all(&self.data_dir)
            .map_err(|e| CronError::SaveFailed(format!("Cannot create data directory: {}", e)))?;

        let file_path = self.data_dir.join("schedules.json");
        std::fs::write(&file_path, json)
            .map_err(|e| CronError::SaveFailed(format!("Write error: {}", e)))?;

        tracing::info!(path = ?file_path, count = persisted.len(), "Saved schedules");
        Ok(())
    }

    pub async fn load(data_dir: PathBuf) -> Result<Self, CronError> {
        let file_path = data_dir.join("schedules.json");
        if !file_path.exists() {
            return Ok(Self::new(data_dir));
        }

        let content = std::fs::read_to_string(&file_path)
            .map_err(|e| CronError::LoadFailed(format!("Read error: {}", e)))?;

        let persisted: Vec<PersistedJob> = serde_json::from_str(&content)
            .map_err(|e| CronError::LoadFailed(format!("Parse error: {}", e)))?;

        let mut jobs = HashMap::new();
        for p in persisted {
            let id = Uuid::parse_str(&p.id)
                .map_err(|e| CronError::LoadFailed(format!("Invalid UUID: {}", e)))?;

            let schedule = Schedule::new(&p.cron_expression)?;

            let state = match p.state.as_str() {
                "Active" => JobState::Active,
                "Paused" => JobState::Paused,
                "Completed" => JobState::Completed,
                "Failed" => JobState::Failed,
                _ => JobState::Active,
            };

            let last_run = p
                .last_run
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                .map(|dt| dt.with_timezone(&Local));

            let next_run = p
                .next_run
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                .map(|dt| dt.with_timezone(&Local));

            let created_at = chrono::DateTime::parse_from_rfc3339(&p.created_at)
                .map(|dt| dt.with_timezone(&Local))
                .unwrap_or_else(|_| Local::now());

            let job = ScheduledJob {
                id,
                name: p.name,
                prompt: p.prompt,
                schedule,
                state,
                last_run,
                next_run,
                run_count: p.run_count,
                created_at,
                max_runs: p.max_runs,
            };

            jobs.insert(id, job);
        }

        tracing::info!(path = ?file_path, count = jobs.len(), "Loaded schedules");
        Ok(Self {
            jobs: Arc::new(RwLock::new(jobs)),
            data_dir,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    fn make_scheduler() -> (JobScheduler, tempfile::TempDir) {
        let tmp = tempfile::tempdir().unwrap();
        let scheduler = JobScheduler::new(tmp.path().to_path_buf());
        (scheduler, tmp)
    }

    #[tokio::test]
    async fn test_create_job() {
        let (scheduler, _tmp) = make_scheduler();
        let id = scheduler
            .create("test".into(), "prompt".into(), "0 * * * * *".into(), None)
            .await
            .unwrap();
        let job = scheduler.get(&id).await.unwrap();
        assert_eq!(job.name, "test");
        assert_eq!(job.prompt, "prompt");
    }

    #[tokio::test]
    async fn test_create_invalid_schedule() {
        let (scheduler, _tmp) = make_scheduler();
        let result = scheduler
            .create("bad".into(), "prompt".into(), "invalid".into(), None)
            .await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_delete_job() {
        let (scheduler, _tmp) = make_scheduler();
        let id = scheduler
            .create("test".into(), "prompt".into(), "0 * * * * *".into(), None)
            .await
            .unwrap();
        scheduler.delete(&id).await.unwrap();
        assert!(scheduler.get(&id).await.is_none());
    }

    #[tokio::test]
    async fn test_delete_nonexistent_job() {
        let (scheduler, _tmp) = make_scheduler();
        let id = Uuid::new_v4();
        let result = scheduler.delete(&id).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_list_jobs() {
        let (scheduler, _tmp) = make_scheduler();
        scheduler
            .create("a".into(), "p".into(), "0 * * * * *".into(), None)
            .await
            .unwrap();
        scheduler
            .create("b".into(), "p".into(), "0 * * * * *".into(), None)
            .await
            .unwrap();
        let list = scheduler.list().await;
        assert_eq!(list.len(), 2);
    }

    #[tokio::test]
    async fn test_list_active_only() {
        let (scheduler, _tmp) = make_scheduler();
        let _id1 = scheduler
            .create("active".into(), "p".into(), "0 * * * * *".into(), None)
            .await
            .unwrap();
        let id2 = scheduler
            .create("paused".into(), "p".into(), "0 * * * * *".into(), None)
            .await
            .unwrap();
        scheduler.pause(&id2).await.unwrap();
        let active = scheduler.list_active().await;
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].name, "active");
    }

    #[tokio::test]
    async fn test_pause_resume() {
        let (scheduler, _tmp) = make_scheduler();
        let id = scheduler
            .create("test".into(), "p".into(), "0 * * * * *".into(), None)
            .await
            .unwrap();
        scheduler.pause(&id).await.unwrap();
        let job = scheduler.get(&id).await.unwrap();
        assert_eq!(job.state, JobState::Paused);

        scheduler.resume(&id).await.unwrap();
        let job = scheduler.get(&id).await.unwrap();
        assert_eq!(job.state, JobState::Active);
    }

    #[tokio::test]
    async fn test_pause_nonexistent_job() {
        let (scheduler, _tmp) = make_scheduler();
        let id = Uuid::new_v4();
        let result = scheduler.pause(&id).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_get_due_jobs() {
        let (scheduler, _tmp) = make_scheduler();
        let id = scheduler
            .create("due".into(), "p".into(), "0 * * * * *".into(), None)
            .await
            .unwrap();

        let mut jobs = scheduler.jobs.write().await;
        if let Some(job) = jobs.get_mut(&id) {
            job.next_run = Some(Local::now() - Duration::minutes(1));
        }
        drop(jobs);

        let due = scheduler.get_due_jobs().await;
        assert_eq!(due.len(), 1);
    }

    #[tokio::test]
    async fn test_save_and_load() {
        let (scheduler, tmp) = make_scheduler();
        scheduler
            .create(
                "persist".into(),
                "prompt".into(),
                "0 * * * * *".into(),
                Some(5),
            )
            .await
            .unwrap();
        scheduler.save().await.unwrap();

        let loaded = JobScheduler::load(tmp.path().to_path_buf()).await.unwrap();
        let list = loaded.list().await;
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "persist");
        assert_eq!(list[0].max_runs, Some(5));
    }

    #[tokio::test]
    async fn test_load_empty_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let scheduler = JobScheduler::load(tmp.path().to_path_buf()).await.unwrap();
        assert_eq!(scheduler.list().await.len(), 0);
    }
}
