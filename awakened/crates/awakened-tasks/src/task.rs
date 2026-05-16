use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;
use uuid::Uuid;

/// Represents the current state of a background task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskState {
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl std::fmt::Display for TaskState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TaskState::Running => write!(f, "running"),
            TaskState::Completed => write!(f, "completed"),
            TaskState::Failed => write!(f, "failed"),
            TaskState::Cancelled => write!(f, "cancelled"),
        }
    }
}

/// A background task that runs asynchronously with output captured to a file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackgroundTask {
    pub id: Uuid,
    pub name: String,
    pub state: TaskState,
    pub command: String,
    pub working_dir: Option<String>,
    pub output_path: PathBuf,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    pub exit_code: Option<i32>,
}

impl BackgroundTask {
    pub fn new(
        name: String,
        command: String,
        working_dir: Option<String>,
        output_path: PathBuf,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            name,
            state: TaskState::Running,
            command,
            working_dir,
            output_path,
            started_at: Utc::now(),
            finished_at: None,
            exit_code: None,
        }
    }

    /// Returns true if the task is currently running.
    pub fn is_running(&self) -> bool {
        self.state == TaskState::Running
    }

    /// Returns the duration the task has been running (or ran for).
    pub fn duration(&self) -> Duration {
        let end = self.finished_at.unwrap_or_else(Utc::now);
        let diff = end - self.started_at;
        diff.to_std().unwrap_or(Duration::ZERO)
    }

    /// Reads the output file, returning up to `max_lines` lines.
    pub fn read_output(&self, max_lines: usize) -> Result<String> {
        if !self.output_path.exists() {
            return Ok(String::new());
        }

        let content = std::fs::read_to_string(&self.output_path)?;
        let lines: Vec<&str> = content.lines().collect();
        let limited = if lines.len() > max_lines {
            &lines[lines.len() - max_lines..]
        } else {
            &lines[..]
        };
        Ok(limited.join("\n"))
    }

    /// Marks the task as completed with an exit code.
    pub fn complete(&mut self, exit_code: i32) {
        self.state = if exit_code == 0 {
            TaskState::Completed
        } else {
            TaskState::Failed
        };
        self.finished_at = Some(Utc::now());
        self.exit_code = Some(exit_code);
    }

    /// Marks the task as cancelled.
    pub fn cancel(&mut self) {
        self.state = TaskState::Cancelled;
        self.finished_at = Some(Utc::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    fn make_task_with_output(content: &str) -> (BackgroundTask, NamedTempFile) {
        let mut tmp = NamedTempFile::new().unwrap();
        writeln!(tmp, "{}", content).unwrap();
        let path = tmp.path().to_path_buf();
        let task = BackgroundTask::new(
            "test".to_string(),
            "echo test".to_string(),
            None,
            path.clone(),
        );
        (task, tmp)
    }

    #[test]
    fn new_task_is_running() {
        let (task, _tmp) = make_task_with_output("");
        assert!(task.is_running());
        assert_eq!(task.state, TaskState::Running);
    }

    #[test]
    fn task_complete_with_zero_exit() {
        let (mut task, _tmp) = make_task_with_output("");
        task.complete(0);
        assert_eq!(task.state, TaskState::Completed);
        assert_eq!(task.exit_code, Some(0));
        assert!(task.finished_at.is_some());
        assert!(!task.is_running());
    }

    #[test]
    fn task_complete_with_nonzero_exit() {
        let (mut task, _tmp) = make_task_with_output("");
        task.complete(1);
        assert_eq!(task.state, TaskState::Failed);
        assert_eq!(task.exit_code, Some(1));
    }

    #[test]
    fn task_cancel() {
        let (mut task, _tmp) = make_task_with_output("");
        task.cancel();
        assert_eq!(task.state, TaskState::Cancelled);
        assert!(task.finished_at.is_some());
        assert!(!task.is_running());
    }

    #[test]
    fn task_duration_positive() {
        let (task, _tmp) = make_task_with_output("");
        let dur = task.duration();
        assert!(dur >= Duration::ZERO);
    }

    #[test]
    fn read_output_returns_content() {
        let (task, _tmp) = make_task_with_output("line1\nline2\nline3");
        let output = task.read_output(10).unwrap();
        assert_eq!(output, "line1\nline2\nline3");
    }

    #[test]
    fn read_output_limits_lines() {
        let (task, _tmp) = make_task_with_output("a\nb\nc\nd\ne");
        let output = task.read_output(2).unwrap();
        assert_eq!(output, "d\ne");
    }

    #[test]
    fn read_output_empty_file() {
        let (task, _tmp) = make_task_with_output("");
        let output = task.read_output(10).unwrap();
        assert_eq!(output, "");
    }

    #[test]
    fn task_state_display() {
        assert_eq!(TaskState::Running.to_string(), "running");
        assert_eq!(TaskState::Completed.to_string(), "completed");
        assert_eq!(TaskState::Failed.to_string(), "failed");
        assert_eq!(TaskState::Cancelled.to_string(), "cancelled");
    }
}
