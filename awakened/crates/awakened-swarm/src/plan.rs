use crate::SwarmError;
use crate::SwarmResult;
use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PlanStatus {
    Draft,
    Active,
    Paused,
    Completed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TaskStatus {
    Pending,
    InProgress,
    Completed,
    Failed,
    Blocked,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanTask {
    pub id: String,
    pub description: String,
    pub assigned_to: Option<Uuid>,
    pub status: TaskStatus,
    pub dependencies: Vec<String>,
    pub result: Option<String>,
}

impl PlanTask {
    pub fn new(id: String, description: String) -> Self {
        debug!(task_id = %id, description = %description, "Creating new plan task");
        Self {
            id,
            description,
            assigned_to: None,
            status: TaskStatus::Pending,
            dependencies: Vec::new(),
            result: None,
        }
    }

    pub fn with_dependencies(mut self, deps: Vec<String>) -> Self {
        self.dependencies = deps;
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwarmPlan {
    pub id: String,
    pub swarm_id: String,
    pub tasks: Vec<PlanTask>,
    pub status: PlanStatus,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl SwarmPlan {
    pub fn new(id: String, swarm_id: String) -> Self {
        info!(plan_id = %id, swarm_id = %swarm_id, "Creating new swarm plan");
        Self {
            id,
            swarm_id,
            tasks: Vec::new(),
            status: PlanStatus::Draft,
            created_at: chrono::Utc::now(),
        }
    }

    pub fn add_task(&mut self, task: PlanTask) {
        info!(plan_id = %self.id, task_id = %task.id, "Adding task to plan");
        self.tasks.push(task);
    }

    pub fn update_task_status(&mut self, task_id: &str, status: TaskStatus) -> SwarmResult<()> {
        debug!(plan_id = %self.id, task_id = %task_id, status = ?status, "Updating task status");
        let task = self
            .tasks
            .iter_mut()
            .find(|t| t.id == task_id)
            .ok_or_else(|| SwarmError::PlanError(format!("Task {} not found", task_id)))?;

        task.status = status;
        self.recalculate_plan_status();
        Ok(())
    }

    pub fn assign_task(&mut self, task_id: &str, agent_id: Uuid) -> SwarmResult<()> {
        info!(plan_id = %self.id, task_id = %task_id, agent_id = %agent_id, "Assigning task");
        let task = self
            .tasks
            .iter_mut()
            .find(|t| t.id == task_id)
            .ok_or_else(|| SwarmError::PlanError(format!("Task {} not found", task_id)))?;

        task.assigned_to = Some(agent_id);
        Ok(())
    }

    pub fn get_ready_tasks(&self) -> Vec<&PlanTask> {
        let completed_ids: std::collections::HashSet<&str> = self
            .tasks
            .iter()
            .filter(|t| matches!(t.status, TaskStatus::Completed))
            .map(|t| t.id.as_str())
            .collect();

        self.tasks
            .iter()
            .filter(|t| {
                matches!(t.status, TaskStatus::Pending)
                    && t.dependencies
                        .iter()
                        .all(|dep| completed_ids.contains(dep.as_str()))
            })
            .collect()
    }

    pub fn progress(&self) -> f64 {
        if self.tasks.is_empty() {
            return 0.0;
        }

        let completed = self
            .tasks
            .iter()
            .filter(|t| matches!(t.status, TaskStatus::Completed))
            .count() as f64;

        let total = self.tasks.len() as f64;
        let pct = completed / total;

        debug!(plan_id = %self.id, progress = pct, "Calculating plan progress");
        pct
    }

    fn recalculate_plan_status(&mut self) {
        if self.tasks.is_empty() {
            return;
        }

        let all_completed = self
            .tasks
            .iter()
            .all(|t| matches!(t.status, TaskStatus::Completed));

        let any_failed = self
            .tasks
            .iter()
            .any(|t| matches!(t.status, TaskStatus::Failed));

        if all_completed {
            self.status = PlanStatus::Completed;
            info!(plan_id = %self.id, "Plan completed");
        } else if any_failed {
            self.status = PlanStatus::Cancelled;
            warn!(plan_id = %self.id, "Plan cancelled due to failed task");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plan_creation() {
        let plan = SwarmPlan::new("plan-1".to_string(), "swarm-1".to_string());
        assert_eq!(plan.id, "plan-1");
        assert_eq!(plan.swarm_id, "swarm-1");
        assert!(matches!(plan.status, PlanStatus::Draft));
    }

    #[test]
    fn test_add_task() {
        let mut plan = SwarmPlan::new("plan-1".to_string(), "swarm-1".to_string());
        let task = PlanTask {
            id: "task-1".to_string(),
            description: "Do something".to_string(),
            assigned_to: None,
            status: TaskStatus::Pending,
            dependencies: vec![],
            result: None,
        };
        plan.add_task(task);
        assert_eq!(plan.tasks.len(), 1);
    }

    #[test]
    fn test_ready_tasks_no_deps() {
        let mut plan = SwarmPlan::new("plan-1".to_string(), "swarm-1".to_string());
        plan.add_task(PlanTask {
            id: "task-1".to_string(),
            description: "Task 1".to_string(),
            assigned_to: None,
            status: TaskStatus::Pending,
            dependencies: vec![],
            result: None,
        });
        plan.add_task(PlanTask {
            id: "task-2".to_string(),
            description: "Task 2".to_string(),
            assigned_to: None,
            status: TaskStatus::Pending,
            dependencies: vec![],
            result: None,
        });
        let ready = plan.get_ready_tasks();
        assert_eq!(ready.len(), 2);
    }

    #[test]
    fn test_ready_tasks_with_deps() {
        let mut plan = SwarmPlan::new("plan-1".to_string(), "swarm-1".to_string());
        plan.add_task(PlanTask {
            id: "task-1".to_string(),
            description: "Task 1".to_string(),
            assigned_to: None,
            status: TaskStatus::Pending,
            dependencies: vec![],
            result: None,
        });
        plan.add_task(PlanTask {
            id: "task-2".to_string(),
            description: "Task 2".to_string(),
            assigned_to: None,
            status: TaskStatus::Pending,
            dependencies: vec!["task-1".to_string()],
            result: None,
        });
        let ready = plan.get_ready_tasks();
        assert_eq!(ready.len(), 1);
        assert_eq!(ready[0].id, "task-1");
    }

    #[test]
    fn test_ready_tasks_after_dependency_completed() {
        let mut plan = SwarmPlan::new("plan-1".to_string(), "swarm-1".to_string());
        plan.add_task(PlanTask {
            id: "task-1".to_string(),
            description: "Task 1".to_string(),
            assigned_to: None,
            status: TaskStatus::Pending,
            dependencies: vec![],
            result: None,
        });
        plan.add_task(PlanTask {
            id: "task-2".to_string(),
            description: "Task 2".to_string(),
            assigned_to: None,
            status: TaskStatus::Pending,
            dependencies: vec!["task-1".to_string()],
            result: None,
        });
        plan.update_task_status("task-1", TaskStatus::Completed)
            .unwrap();
        let ready = plan.get_ready_tasks();
        assert_eq!(ready.len(), 1);
        assert_eq!(ready[0].id, "task-2");
    }

    #[test]
    fn test_progress_calculation() {
        let mut plan = SwarmPlan::new("plan-1".to_string(), "swarm-1".to_string());
        plan.add_task(PlanTask {
            id: "task-1".to_string(),
            description: "Task 1".to_string(),
            assigned_to: None,
            status: TaskStatus::Completed,
            dependencies: vec![],
            result: None,
        });
        plan.add_task(PlanTask {
            id: "task-2".to_string(),
            description: "Task 2".to_string(),
            assigned_to: None,
            status: TaskStatus::Pending,
            dependencies: vec![],
            result: None,
        });
        assert_eq!(plan.progress(), 0.5);
    }

    #[test]
    fn test_progress_empty_plan() {
        let plan = SwarmPlan::new("plan-1".to_string(), "swarm-1".to_string());
        assert_eq!(plan.progress(), 0.0);
    }

    #[test]
    fn test_update_task_status() {
        let mut plan = SwarmPlan::new("plan-1".to_string(), "swarm-1".to_string());
        plan.add_task(PlanTask {
            id: "task-1".to_string(),
            description: "Task 1".to_string(),
            assigned_to: None,
            status: TaskStatus::Pending,
            dependencies: vec![],
            result: None,
        });
        plan.update_task_status("task-1", TaskStatus::InProgress)
            .unwrap();
        assert!(matches!(plan.tasks[0].status, TaskStatus::InProgress));
    }

    #[test]
    fn test_update_task_status_nonexistent() {
        let mut plan = SwarmPlan::new("plan-1".to_string(), "swarm-1".to_string());
        assert!(plan
            .update_task_status("nonexistent", TaskStatus::InProgress)
            .is_err());
    }

    #[test]
    fn test_assign_task() {
        let mut plan = SwarmPlan::new("plan-1".to_string(), "swarm-1".to_string());
        plan.add_task(PlanTask {
            id: "task-1".to_string(),
            description: "Task 1".to_string(),
            assigned_to: None,
            status: TaskStatus::Pending,
            dependencies: vec![],
            result: None,
        });
        let agent_id = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        plan.assign_task("task-1", agent_id).unwrap();
        assert_eq!(plan.tasks[0].assigned_to, Some(agent_id));
    }

    #[test]
    fn test_plan_completes_when_all_tasks_done() {
        let mut plan = SwarmPlan::new("plan-1".to_string(), "swarm-1".to_string());
        plan.add_task(PlanTask {
            id: "task-1".to_string(),
            description: "Task 1".to_string(),
            assigned_to: None,
            status: TaskStatus::Pending,
            dependencies: vec![],
            result: None,
        });
        plan.add_task(PlanTask {
            id: "task-2".to_string(),
            description: "Task 2".to_string(),
            assigned_to: None,
            status: TaskStatus::Pending,
            dependencies: vec![],
            result: None,
        });
        plan.update_task_status("task-1", TaskStatus::Completed)
            .unwrap();
        assert!(matches!(plan.status, PlanStatus::Draft));
        plan.update_task_status("task-2", TaskStatus::Completed)
            .unwrap();
        assert!(matches!(plan.status, PlanStatus::Completed));
    }

    #[test]
    fn test_task_builder_with_dependencies() {
        let task = PlanTask::new("task-1".to_string(), "Do something".to_string())
            .with_dependencies(vec!["task-0".to_string()]);
        assert_eq!(task.dependencies, vec!["task-0".to_string()]);
        assert!(matches!(task.status, TaskStatus::Pending));
    }
}
