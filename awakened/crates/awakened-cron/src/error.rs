use thiserror::Error;

#[derive(Debug, Error)]
pub enum CronError {
    #[error("Invalid schedule: {0}")]
    InvalidSchedule(String),

    #[error("Job not found: {0}")]
    JobNotFound(String),

    #[error("Failed to create job: {0}")]
    CreateFailed(String),

    #[error("Failed to save schedules: {0}")]
    SaveFailed(String),

    #[error("Failed to load schedules: {0}")]
    LoadFailed(String),
}
