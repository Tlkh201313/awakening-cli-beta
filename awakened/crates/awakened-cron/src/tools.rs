use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::CronError;
use crate::scheduler::JobScheduler;

pub type CreateScheduleTool = CreateScheduleInput;
pub type ListSchedulesTool = ();
pub type DeleteScheduleTool = IdInput;
pub type PauseScheduleTool = IdInput;
pub type ResumeScheduleTool = IdInput;

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateScheduleInput {
    pub name: String,
    pub prompt: String,
    pub cron_expr: String,
    pub max_runs: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateScheduleOutput {
    pub id: String,
    pub name: String,
    pub next_run: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ScheduleSummary {
    pub id: String,
    pub name: String,
    pub cron_expression: String,
    pub state: String,
    pub run_count: u32,
    pub next_run: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct IdInput {
    pub id: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct IdOutput {
    pub success: bool,
    pub message: String,
}

pub async fn create_schedule(
    scheduler: &JobScheduler,
    input: CreateScheduleInput,
) -> Result<CreateScheduleOutput, CronError> {
    let id = scheduler
        .create(
            input.name.clone(),
            input.prompt,
            input.cron_expr,
            input.max_runs,
        )
        .await?;

    let job = scheduler.get(&id).await.unwrap();
    Ok(CreateScheduleOutput {
        id: id.to_string(),
        name: input.name,
        next_run: job.next_run.map(|dt| dt.to_rfc3339()),
    })
}

pub async fn list_schedules(scheduler: &JobScheduler) -> Vec<ScheduleSummary> {
    scheduler
        .list()
        .await
        .into_iter()
        .map(|j| ScheduleSummary {
            id: j.id.to_string(),
            name: j.name,
            cron_expression: j.schedule.cron_expression,
            state: match j.state {
                crate::job::JobState::Active => "Active".into(),
                crate::job::JobState::Paused => "Paused".into(),
                crate::job::JobState::Completed => "Completed".into(),
                crate::job::JobState::Failed => "Failed".into(),
            },
            run_count: j.run_count,
            next_run: j.next_run.map(|dt| dt.to_rfc3339()),
        })
        .collect()
}

pub async fn delete_schedule(
    scheduler: &JobScheduler,
    input: IdInput,
) -> Result<IdOutput, CronError> {
    let id = Uuid::parse_str(&input.id)
        .map_err(|e| CronError::InvalidSchedule(format!("Invalid UUID: {}", e)))?;
    scheduler.delete(&id).await?;
    Ok(IdOutput {
        success: true,
        message: format!("Schedule {} deleted", input.id),
    })
}

pub async fn pause_schedule(
    scheduler: &JobScheduler,
    input: IdInput,
) -> Result<IdOutput, CronError> {
    let id = Uuid::parse_str(&input.id)
        .map_err(|e| CronError::InvalidSchedule(format!("Invalid UUID: {}", e)))?;
    scheduler.pause(&id).await?;
    Ok(IdOutput {
        success: true,
        message: format!("Schedule {} paused", input.id),
    })
}

pub async fn resume_schedule(
    scheduler: &JobScheduler,
    input: IdInput,
) -> Result<IdOutput, CronError> {
    let id = Uuid::parse_str(&input.id)
        .map_err(|e| CronError::InvalidSchedule(format!("Invalid UUID: {}", e)))?;
    scheduler.resume(&id).await?;
    Ok(IdOutput {
        success: true,
        message: format!("Schedule {} resumed", input.id),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_scheduler() -> (JobScheduler, tempfile::TempDir) {
        let tmp = tempfile::tempdir().unwrap();
        let scheduler = JobScheduler::new(tmp.path().to_path_buf());
        (scheduler, tmp)
    }

    #[tokio::test]
    async fn test_create_schedule_tool() {
        let (scheduler, _tmp) = make_scheduler();
        let input = CreateScheduleInput {
            name: "daily backup".into(),
            prompt: "Run daily backup".into(),
            cron_expr: "@daily".into(),
            max_runs: None,
        };
        let output = create_schedule(&scheduler, input).await.unwrap();
        assert_eq!(output.name, "daily backup");
        assert!(Uuid::parse_str(&output.id).is_ok());
        assert!(output.next_run.is_some());
    }

    #[tokio::test]
    async fn test_list_schedules_tool() {
        let (scheduler, _tmp) = make_scheduler();
        scheduler
            .create("job1".into(), "p1".into(), "0 * * * * *".into(), None)
            .await
            .unwrap();
        scheduler
            .create("job2".into(), "p2".into(), "0 * * * * *".into(), None)
            .await
            .unwrap();

        let list = list_schedules(&scheduler).await;
        assert_eq!(list.len(), 2);
        assert!(list.iter().any(|s| s.name == "job1"));
        assert!(list.iter().any(|s| s.name == "job2"));
    }

    #[tokio::test]
    async fn test_delete_schedule_tool() {
        let (scheduler, _tmp) = make_scheduler();
        let id = scheduler
            .create("del".into(), "p".into(), "0 * * * * *".into(), None)
            .await
            .unwrap();

        let input = IdInput { id: id.to_string() };
        let output = delete_schedule(&scheduler, input).await.unwrap();
        assert!(output.success);
        assert!(scheduler.get(&id).await.is_none());
    }

    #[tokio::test]
    async fn test_pause_schedule_tool() {
        let (scheduler, _tmp) = make_scheduler();
        let id = scheduler
            .create("pause".into(), "p".into(), "0 * * * * *".into(), None)
            .await
            .unwrap();

        let input = IdInput { id: id.to_string() };
        let output = pause_schedule(&scheduler, input).await.unwrap();
        assert!(output.success);

        let job = scheduler.get(&id).await.unwrap();
        assert_eq!(job.state, crate::job::JobState::Paused);
    }

    #[tokio::test]
    async fn test_resume_schedule_tool() {
        let (scheduler, _tmp) = make_scheduler();
        let id = scheduler
            .create("resume".into(), "p".into(), "0 * * * * *".into(), None)
            .await
            .unwrap();
        scheduler.pause(&id).await.unwrap();

        let input = IdInput { id: id.to_string() };
        let output = resume_schedule(&scheduler, input).await.unwrap();
        assert!(output.success);

        let job = scheduler.get(&id).await.unwrap();
        assert_eq!(job.state, crate::job::JobState::Active);
    }

    #[tokio::test]
    async fn test_tool_invalid_uuid() {
        let (scheduler, _tmp) = make_scheduler();
        let input = IdInput {
            id: "not-a-uuid".into(),
        };
        let result = delete_schedule(&scheduler, input).await;
        assert!(result.is_err());
    }
}
