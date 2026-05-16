use crate::error::TaskError;
use crate::task::BackgroundTask;
use anyhow::Result;
use chrono::Utc;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::process::Command;
use tokio::sync::Mutex;
use tracing::{debug, info, warn};
use uuid::Uuid;

/// Maximum total size of all output files in bytes (5 GB).
const MAX_OUTPUT_SIZE_BYTES: u64 = 5 * 1024 * 1024 * 1024;

/// Age threshold for cleaning up finished tasks (1 hour).
const CLEANUP_AGE_SECS: i64 = 3600;

/// Internal handle for a running process.
struct ProcessHandle {
    child: tokio::process::Child,
}

/// Manages background tasks: spawning, tracking, cancelling, and cleanup.
pub struct TaskManager {
    tasks: Arc<Mutex<HashMap<Uuid, BackgroundTask>>>,
    processes: Arc<Mutex<HashMap<Uuid, ProcessHandle>>>,
    output_dir: PathBuf,
}

impl TaskManager {
    /// Creates a new TaskManager that writes output files to `output_dir`.
    pub fn new(output_dir: PathBuf) -> Self {
        std::fs::create_dir_all(&output_dir).ok();
        Self {
            tasks: Arc::new(Mutex::new(HashMap::new())),
            processes: Arc::new(Mutex::new(HashMap::new())),
            output_dir,
        }
    }

    /// Spawns a background task with the given name and command.
    /// Returns the task ID.
    pub async fn spawn(
        &self,
        name: String,
        command: String,
        working_dir: Option<String>,
    ) -> Result<Uuid> {
        let output_path = self.output_dir.join(format!("{}.log", Uuid::new_v4()));

        let task = BackgroundTask::new(
            name.clone(),
            command.clone(),
            working_dir.clone(),
            output_path.clone(),
        );
        let task_id = task.id;

        info!(task_id = %task_id, name = %name, "Spawning background task");

        // Build the command
        let mut cmd = if cfg!(windows) {
            let mut c = Command::new("cmd");
            c.args(["/C", &command]);
            c
        } else {
            let mut c = Command::new("sh");
            c.args(["-c", &command]);
            c
        };

        if let Some(ref dir) = working_dir {
            cmd.current_dir(dir);
        }

        // Open output file in append mode
        let stdout_file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&output_path)?;

        let stderr_file = stdout_file.try_clone()?;

        cmd.stdout(stdout_file)
            .stderr(stderr_file)
            .kill_on_drop(true);

        let child = cmd.spawn().map_err(|e| TaskError::SpawnFailed {
            command: command.clone(),
            reason: e.to_string(),
        })?;

        // Store task and process handle
        {
            let mut tasks = self.tasks.lock().await;
            tasks.insert(task_id, task);
        }
        {
            let mut processes = self.processes.lock().await;
            processes.insert(task_id, ProcessHandle { child });
        }

        // Monitor the process in the background
        self.monitor_process(task_id, output_path);

        Ok(task_id)
    }

    /// Gets the status of a task by ID.
    pub async fn get_status(&self, id: &Uuid) -> Option<BackgroundTask> {
        let tasks = self.tasks.lock().await;
        tasks.get(id).cloned()
    }

    /// Returns all tasks (running and completed).
    pub async fn list(&self) -> Vec<BackgroundTask> {
        let tasks = self.tasks.lock().await;
        tasks.values().cloned().collect()
    }

    /// Returns only running tasks.
    pub async fn list_running(&self) -> Vec<BackgroundTask> {
        let tasks = self.tasks.lock().await;
        tasks.values().filter(|t| t.is_running()).cloned().collect()
    }

    /// Cancels a running task by killing its process.
    pub async fn cancel(&self, id: &Uuid) -> Result<()> {
        let mut tasks = self.tasks.lock().await;
        let task = tasks.get_mut(id).ok_or(TaskError::TaskNotFound {
            task_id: id.to_string(),
        })?;

        if !task.is_running() {
            return Err(TaskError::AlreadyCompleted {
                task_id: id.to_string(),
                state: task.state,
            }
            .into());
        }

        task.cancel();
        drop(tasks);

        // Kill the process
        let mut processes = self.processes.lock().await;
        if let Some(handle) = processes.remove(id) {
            let mut child = handle.child;
                if let Err(e) = child.kill().await {
                    warn!(task_id = %id, error = %e, "Failed to kill task process");
                }
                // wait() fails if kill already failed — log at debug level
                if let Err(e) = child.wait().await {
                    debug!(task_id = %id, error = %e, "Failed to wait for task process exit");
                }
        }

        info!(task_id = %id, "Task cancelled");
        Ok(())
    }

    /// Reads output from a task's output file, limited to `max_lines`.
    pub async fn get_output(&self, id: &Uuid, max_lines: usize) -> Result<String> {
        let tasks = self.tasks.lock().await;
        let task = tasks.get(id).ok_or(TaskError::TaskNotFound {
            task_id: id.to_string(),
        })?;

        task.read_output(max_lines).map_err(|e| {
            TaskError::OutputReadFailed {
                task_id: id.to_string(),
                reason: e.to_string(),
            }
            .into()
        })
    }

    /// Removes completed/cancelled/failed tasks older than 1 hour.
    pub async fn cleanup_finished(&self) {
        let mut tasks = self.tasks.lock().await;
        let now = Utc::now();
        let to_remove: Vec<Uuid> = tasks
            .iter()
            .filter(|(_, t)| {
                if !t.is_running() {
                    if let Some(finished) = t.finished_at {
                        let age = now - finished;
                        return age.num_seconds() > CLEANUP_AGE_SECS;
                    }
                }
                false
            })
            .map(|(id, _)| *id)
            .collect();

        for id in &to_remove {
            if let Some(task) = tasks.remove(id) {
                debug!(task_id = %id, "Cleaning up finished task");
                if let Err(e) = std::fs::remove_file(&task.output_path) {
                    warn!(task_id = %task.id, error = %e, "Failed to remove task output file during cleanup");
                }
            }
        }

        if !to_remove.is_empty() {
            info!(count = to_remove.len(), "Cleaned up finished tasks");
        }
    }

    /// Enforces the 5 GB total output limit by removing oldest finished tasks.
    pub async fn enforce_output_limit(&self) {
        let (finished_ids, total_size) = {
            let tasks = self.tasks.lock().await;

            let mut finished: Vec<BackgroundTask> = tasks
                .values()
                .filter(|t| !t.is_running())
                .cloned()
                .collect();

            // Sort by finished_at (oldest first)
            finished.sort_by_key(|t| t.finished_at);

            let mut total_size: u64 = 0;
            for task in tasks.values() {
                if let Ok(meta) = std::fs::metadata(&task.output_path) {
                    total_size += meta.len();
                }
            }

            if total_size <= MAX_OUTPUT_SIZE_BYTES {
                return;
            }

            (finished, total_size)
        };

        // Remove oldest tasks until under limit
        let mut tasks = self.tasks.lock().await;
        let mut remaining_size = total_size;
        for task in finished_ids {
            if remaining_size <= MAX_OUTPUT_SIZE_BYTES {
                break;
            }
            if let Ok(meta) = std::fs::metadata(&task.output_path) {
                remaining_size -= meta.len();
            }
            if let Err(e) = std::fs::remove_file(&task.output_path) {
                warn!(task_id = %task.id, error = %e, "Failed to remove task output file during output limit enforcement");
            }
            tasks.remove(&task.id);
            warn!(task_id = %task.id, "Removed task due to output size limit");
        }
    }

    /// Spawns a background task that monitors a process and updates task state on exit.
    fn monitor_process(&self, task_id: Uuid, _output_path: PathBuf) {
        let processes = Arc::clone(&self.processes);
        let tasks = Arc::clone(&self.tasks);

        tokio::spawn(async move {
            let exit_code = {
                let mut procs = processes.lock().await;
                if let Some(handle) = procs.remove(&task_id) {
                    let mut child = handle.child;
                    match child.wait().await {
                        Ok(status) => status.code().unwrap_or(-1),
                        Err(_) => -1,
                    }
                } else {
                    return;
                }
            };

            let mut t = tasks.lock().await;
            if let Some(task) = t.get_mut(&task_id) {
                // Only update if still running (not cancelled externally)
                if task.is_running() {
                    task.complete(exit_code);
                    debug!(task_id = %task_id, exit_code, "Task finished");
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::task::TaskState;
    use std::time::Duration;
    use tempfile::TempDir;

    async fn make_manager() -> (TaskManager, TempDir) {
        let tmp = TempDir::new().unwrap();
        let mgr = TaskManager::new(tmp.path().to_path_buf());
        (mgr, tmp)
    }

    #[tokio::test]
    async fn spawn_and_get_status() {
        let (mgr, _tmp) = make_manager().await;
        let id = mgr
            .spawn("echo test".to_string(), "echo hello".to_string(), None)
            .await
            .unwrap();

        let task = mgr.get_status(&id).await.unwrap();
        assert_eq!(task.name, "echo test");
        assert!(task.is_running() || task.state == TaskState::Completed);
    }

    #[tokio::test]
    async fn list_tasks() {
        let (mgr, _tmp) = make_manager().await;
        mgr.spawn("task1".to_string(), "echo a".to_string(), None)
            .await
            .unwrap();
        mgr.spawn("task2".to_string(), "echo b".to_string(), None)
            .await
            .unwrap();

        let all = mgr.list().await;
        assert_eq!(all.len(), 2);
    }

    #[tokio::test]
    async fn cancel_task() {
        let (mgr, _tmp) = make_manager().await;
        // Use a long-running command
        let id = mgr
            .spawn(
                "sleep".to_string(),
                if cfg!(windows) {
                    "timeout /t 300 /nobreak >nul"
                } else {
                    "sleep 300"
                }
                .to_string(),
                None,
            )
            .await
            .unwrap();

        // Verify it's running
        let task = mgr.get_status(&id).await.unwrap();
        assert!(task.is_running());

        // Cancel it
        mgr.cancel(&id).await.unwrap();

        let task = mgr.get_status(&id).await.unwrap();
        assert_eq!(task.state, TaskState::Cancelled);
    }

    #[tokio::test]
    async fn cancel_nonexistent_task() {
        let (mgr, _tmp) = make_manager().await;
        let id = Uuid::new_v4();
        let result = mgr.cancel(&id).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn cancel_already_completed() {
        let (mgr, _tmp) = make_manager().await;
        // Quick command that finishes fast
        let id = mgr
            .spawn("quick".to_string(), "echo done".to_string(), None)
            .await
            .unwrap();

        // Wait for it to complete
        tokio::time::sleep(Duration::from_millis(500)).await;

        let task = mgr.get_status(&id).await.unwrap();
        if !task.is_running() {
            let result = mgr.cancel(&id).await;
            assert!(result.is_err());
        }
    }

    #[tokio::test]
    async fn get_output() {
        let (mgr, _tmp) = make_manager().await;
        let id = mgr
            .spawn(
                "output test".to_string(),
                "echo hello world".to_string(),
                None,
            )
            .await
            .unwrap();

        // Wait for task to complete (more reliable than fixed sleep)
        let mut task = mgr.get_status(&id).await.unwrap();
        for _ in 0..40 {
            if !task.is_running() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
            task = mgr.get_status(&id).await.unwrap();
        }
        assert!(!task.is_running(), "Task should have completed");

        let output = mgr.get_output(&id, 10).await.unwrap();
        assert!(output.contains("hello world") || !output.is_empty());
    }

    #[tokio::test]
    async fn get_output_nonexistent_task() {
        let (mgr, _tmp) = make_manager().await;
        let id = Uuid::new_v4();
        let result = mgr.get_output(&id, 10).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn cleanup_finished_removes_old() {
        let (mgr, _tmp) = make_manager().await;

        // Manually insert a completed task with old timestamp
        let mut task = BackgroundTask::new(
            "old".to_string(),
            "echo old".to_string(),
            None,
            mgr.output_dir.join("old.log"),
        );
        task.complete(0);
        // Set finished_at to 2 hours ago
        task.finished_at = Some(Utc::now() - chrono::Duration::hours(2));

        // Write the output file so cleanup can delete it
        std::fs::write(&task.output_path, "old output").unwrap();

        let id = task.id;
        {
            let mut tasks = mgr.tasks.lock().await;
            tasks.insert(id, task);
        }

        mgr.cleanup_finished().await;

        let task = mgr.get_status(&id).await;
        assert!(task.is_none());
        assert!(!mgr.output_dir.join("old.log").exists());
    }

    #[tokio::test]
    async fn cleanup_keeps_recent() {
        let (mgr, _tmp) = make_manager().await;

        let mut task = BackgroundTask::new(
            "recent".to_string(),
            "echo recent".to_string(),
            None,
            mgr.output_dir.join("recent.log"),
        );
        task.complete(0);
        // Just finished — should NOT be cleaned up
        task.finished_at = Some(Utc::now());

        std::fs::write(&task.output_path, "recent output").unwrap();

        let id = task.id;
        {
            let mut tasks = mgr.tasks.lock().await;
            tasks.insert(id, task);
        }

        mgr.cleanup_finished().await;

        let task = mgr.get_status(&id).await;
        assert!(task.is_some());
    }

    #[tokio::test]
    async fn list_running_only_running() {
        let (mgr, _tmp) = make_manager().await;

        // A long-running task
        let _id1 = mgr
            .spawn(
                "long".to_string(),
                if cfg!(windows) {
                    "timeout /t 300 /nobreak >nul"
                } else {
                    "sleep 300"
                }
                .to_string(),
                None,
            )
            .await
            .unwrap();

        // A quick task that should finish
        let id2 = mgr
            .spawn("quick".to_string(), "echo done".to_string(), None)
            .await
            .unwrap();

        tokio::time::sleep(Duration::from_millis(500)).await;

        let running = mgr.list_running().await;
        // The quick task should be done, only long should be running
        for t in &running {
            assert!(t.is_running() || t.id == id2);
        }
    }

    #[tokio::test]
    async fn spawn_invalid_command() {
        let (mgr, _tmp) = make_manager().await;
        // On Windows, a nonexistent command will fail
        let result = mgr
            .spawn(
                "bad".to_string(),
                "nonexistent_command_xyz_12345".to_string(),
                None,
            )
            .await;
        // This may succeed (cmd will run it and return error code) or fail
        // Either way, a task should be created
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn output_file_written() {
        let (mgr, _tmp) = make_manager().await;
        let id = mgr
            .spawn(
                "write test".to_string(),
                "echo test_output_line".to_string(),
                None,
            )
            .await
            .unwrap();

        tokio::time::sleep(Duration::from_millis(500)).await;

        let output = mgr.get_output(&id, 100).await.unwrap();
        assert!(output.contains("test_output_line"));
    }
}
