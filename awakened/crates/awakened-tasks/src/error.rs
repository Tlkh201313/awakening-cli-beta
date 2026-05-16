use crate::task::TaskState;

/// Errors that can occur during task management.
#[derive(Debug, thiserror::Error)]
pub enum TaskError {
    #[error("Task not found: {task_id}")]
    TaskNotFound { task_id: String },

    #[error("Failed to spawn command '{command}': {reason}")]
    SpawnFailed { command: String, reason: String },

    #[error("Failed to cancel task: {task_id}")]
    CancelFailed { task_id: String },

    #[error("Failed to read output for task {task_id}: {reason}")]
    OutputReadFailed { task_id: String, reason: String },

    #[error("Output size limit exceeded")]
    OutputLimitExceeded,

    #[error("Task {task_id} is already {state}")]
    AlreadyCompleted { task_id: String, state: TaskState },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_not_found_display() {
        let err = TaskError::TaskNotFound {
            task_id: "abc-123".to_string(),
        };
        assert!(err.to_string().contains("abc-123"));
        assert!(err.to_string().contains("not found"));
    }

    #[test]
    fn spawn_failed_display() {
        let err = TaskError::SpawnFailed {
            command: "echo test".to_string(),
            reason: "permission denied".to_string(),
        };
        assert!(err.to_string().contains("echo test"));
        assert!(err.to_string().contains("permission denied"));
    }

    #[test]
    fn cancel_failed_display() {
        let err = TaskError::CancelFailed {
            task_id: "xyz".to_string(),
        };
        assert!(err.to_string().contains("xyz"));
    }

    #[test]
    fn output_read_failed_display() {
        let err = TaskError::OutputReadFailed {
            task_id: "abc".to_string(),
            reason: "file not found".to_string(),
        };
        assert!(err.to_string().contains("abc"));
        assert!(err.to_string().contains("file not found"));
    }

    #[test]
    fn output_limit_exceeded_display() {
        let err = TaskError::OutputLimitExceeded;
        assert!(err.to_string().contains("limit exceeded"));
    }

    #[test]
    fn already_completed_display() {
        let err = TaskError::AlreadyCompleted {
            task_id: "abc".to_string(),
            state: TaskState::Completed,
        };
        assert!(err.to_string().contains("abc"));
        assert!(err.to_string().contains("completed"));
    }
}
