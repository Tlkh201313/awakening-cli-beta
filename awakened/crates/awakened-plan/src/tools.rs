use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use async_trait::async_trait;
use awakened_tools::tool::{Tool, ToolParam, ToolParamType, ToolResult};
use serde_json::Value;
use tracing::info;

use crate::mode::PlanMode;
use crate::plan::Plan;
use crate::step::PlanStep;

/// Shared registry holding plans and the current mode.
#[derive(Default)]
pub struct PlanRegistry {
    plans: Vec<Plan>,
    mode: PlanMode,
}

impl PlanRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mode(&self) -> PlanMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: PlanMode) {
        self.mode = mode;
    }

    pub fn add_plan(&mut self, plan: Plan) {
        self.plans.push(plan);
    }

    pub fn plans(&self) -> &[Plan] {
        &self.plans
    }

    pub fn get_plan_mut(&mut self, id: uuid::Uuid) -> Option<&mut Plan> {
        self.plans.iter_mut().find(|p| p.id == id)
    }
}

pub type SharedRegistry = Arc<Mutex<PlanRegistry>>;

/// Tool to switch into plan mode.
pub struct EnterPlanModeTool {
    registry: SharedRegistry,
}

impl EnterPlanModeTool {
    pub fn new(registry: SharedRegistry) -> Self {
        Self { registry }
    }
}

#[async_trait]
impl Tool for EnterPlanModeTool {
    fn name(&self) -> &str {
        "enter_plan_mode"
    }

    fn description(&self) -> &str {
        "Switch into read-only plan mode for planning before execution"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![]
    }

    async fn execute(&self, _params: HashMap<String, Value>) -> Result<ToolResult> {
        let mut registry = self.registry.lock().unwrap();
        registry.set_mode(PlanMode::On);
        info!("Entered plan mode");
        Ok(
            ToolResult::success("Plan mode activated. You are now in read-only planning mode.")
                .with_metadata(serde_json::json!({"mode": "On"})),
        )
    }
}

/// Tool to exit plan mode.
pub struct ExitPlanModeTool {
    registry: SharedRegistry,
}

impl ExitPlanModeTool {
    pub fn new(registry: SharedRegistry) -> Self {
        Self { registry }
    }
}

#[async_trait]
impl Tool for ExitPlanModeTool {
    fn name(&self) -> &str {
        "exit_plan_mode"
    }

    fn description(&self) -> &str {
        "Exit plan mode and return to normal execution"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![]
    }

    async fn execute(&self, _params: HashMap<String, Value>) -> Result<ToolResult> {
        let mut registry = self.registry.lock().unwrap();
        registry.set_mode(PlanMode::Off);
        info!("Exited plan mode");
        Ok(
            ToolResult::success("Plan mode deactivated. Normal execution resumed.")
                .with_metadata(serde_json::json!({"mode": "Off"})),
        )
    }
}

/// Tool to create a new plan with steps.
pub struct CreatePlanTool {
    registry: SharedRegistry,
}

impl CreatePlanTool {
    pub fn new(registry: SharedRegistry) -> Self {
        Self { registry }
    }
}

#[async_trait]
impl Tool for CreatePlanTool {
    fn name(&self) -> &str {
        "create_plan"
    }

    fn description(&self) -> &str {
        "Create a new plan with a title, description, and optional steps"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "title".to_string(),
                param_type: ToolParamType::String,
                description: "Title of the plan".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "description".to_string(),
                param_type: ToolParamType::String,
                description: "Description of the plan".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "steps".to_string(),
                param_type: ToolParamType::Array,
                description: "Array of step descriptions".to_string(),
                required: false,
                default: Some(Value::Array(vec![])),
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> Result<ToolResult> {
        let title = match params.get("title").and_then(|v| v.as_str()) {
            Some(t) => t.to_string(),
            None => return Ok(ToolResult::error("Missing required parameter: title")),
        };

        let description = match params.get("description").and_then(|v| v.as_str()) {
            Some(d) => d.to_string(),
            None => return Ok(ToolResult::error("Missing required parameter: description")),
        };

        let mut plan = Plan::new(&title, &description);

        if let Some(Value::Array(steps)) = params.get("steps") {
            for step_value in steps {
                if let Some(desc) = step_value.as_str() {
                    plan.add_step(PlanStep::new(desc));
                } else if let Some(obj) = step_value.as_object() {
                    let step_desc = obj
                        .get("description")
                        .and_then(|v| v.as_str())
                        .unwrap_or("unnamed step")
                        .to_string();
                    let mut step = PlanStep::new(&step_desc);
                    if let Some(Value::Array(tools)) = obj.get("tools_needed") {
                        step.tools_needed = tools
                            .iter()
                            .filter_map(|v| v.as_str().map(String::from))
                            .collect();
                    }
                    if let Some(Value::Array(files)) = obj.get("files_affected") {
                        step.files_affected = files
                            .iter()
                            .filter_map(|v| v.as_str().map(String::from))
                            .collect();
                    }
                    plan.add_step(step);
                }
            }
        }

        let plan_id = plan.id;
        let step_count = plan.steps.len();

        let mut registry = self.registry.lock().unwrap();
        registry.add_plan(plan);

        info!(plan_id = %plan_id, "Created plan: {}", title);
        Ok(ToolResult::success(format!(
            "Plan '{}' created with {} step(s)",
            title, step_count
        ))
        .with_metadata(serde_json::json!({
            "plan_id": plan_id.to_string(),
            "title": title,
            "step_count": step_count,
        })))
    }
}

/// Tool to update a step's state.
pub struct UpdatePlanStepTool {
    registry: SharedRegistry,
}

impl UpdatePlanStepTool {
    pub fn new(registry: SharedRegistry) -> Self {
        Self { registry }
    }
}

#[async_trait]
impl Tool for UpdatePlanStepTool {
    fn name(&self) -> &str {
        "update_plan_step"
    }

    fn description(&self) -> &str {
        "Update the state of a specific step in a plan"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![
            ToolParam {
                name: "plan_id".to_string(),
                param_type: ToolParamType::String,
                description: "UUID of the plan".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "step_index".to_string(),
                param_type: ToolParamType::Integer,
                description: "Index of the step to update".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "action".to_string(),
                param_type: ToolParamType::String,
                description: "Action: start, complete, skip, or fail".to_string(),
                required: true,
                default: None,
            },
            ToolParam {
                name: "reason".to_string(),
                param_type: ToolParamType::String,
                description: "Reason for failure (only used with action=fail)".to_string(),
                required: false,
                default: None,
            },
        ]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> Result<ToolResult> {
        let plan_id_str = match params.get("plan_id").and_then(|v| v.as_str()) {
            Some(id) => id.to_string(),
            None => return Ok(ToolResult::error("Missing required parameter: plan_id")),
        };

        let plan_id = match uuid::Uuid::parse_str(&plan_id_str) {
            Ok(id) => id,
            Err(_) => {
                return Ok(ToolResult::error(format!(
                    "Invalid plan_id: {}",
                    plan_id_str
                )))
            }
        };

        let step_index = match params.get("step_index").and_then(|v| v.as_i64()) {
            Some(i) => i as usize,
            None => return Ok(ToolResult::error("Missing required parameter: step_index")),
        };

        let action = match params.get("action").and_then(|v| v.as_str()) {
            Some(a) => a.to_string(),
            None => return Ok(ToolResult::error("Missing required parameter: action")),
        };

        let mut registry = self.registry.lock().unwrap();
        let plan = match registry.get_plan_mut(plan_id) {
            Some(p) => p,
            None => {
                return Ok(ToolResult::error(format!(
                    "Plan not found: {}",
                    plan_id_str
                )));
            }
        };

        let step = match plan.steps.get_mut(step_index) {
            Some(s) => s,
            None => {
                return Ok(ToolResult::error(format!(
                    "Step not found at index: {}",
                    step_index
                )));
            }
        };

        let result = match action.as_str() {
            "start" => step.start(),
            "complete" => step.complete(),
            "skip" => step.skip(),
            "fail" => {
                let reason = params
                    .get("reason")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown error");
                step.fail(reason)
            }
            other => return Ok(ToolResult::error(format!("Unknown action: {}", other))),
        };

        match result {
            Ok(()) => {
                info!(plan_id = %plan_id, step_index, action, "Updated plan step");
                Ok(ToolResult::success(format!(
                    "Step {} action '{}' applied successfully",
                    step_index, action
                ))
                .with_metadata(serde_json::json!({
                    "plan_id": plan_id_str,
                    "step_index": step_index,
                    "action": action,
                    "new_state": format!("{:?}", step.state),
                })))
            }
            Err(e) => Ok(ToolResult::error(e.to_string())),
        }
    }
}

/// Tool to approve a plan for execution.
pub struct ApprovePlanTool {
    registry: SharedRegistry,
}

impl ApprovePlanTool {
    pub fn new(registry: SharedRegistry) -> Self {
        Self { registry }
    }
}

#[async_trait]
impl Tool for ApprovePlanTool {
    fn name(&self) -> &str {
        "approve_plan"
    }

    fn description(&self) -> &str {
        "Approve a plan for execution"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![ToolParam {
            name: "plan_id".to_string(),
            param_type: ToolParamType::String,
            description: "UUID of the plan to approve".to_string(),
            required: true,
            default: None,
        }]
    }

    async fn execute(&self, params: HashMap<String, Value>) -> Result<ToolResult> {
        let plan_id_str = match params.get("plan_id").and_then(|v| v.as_str()) {
            Some(id) => id.to_string(),
            None => return Ok(ToolResult::error("Missing required parameter: plan_id")),
        };

        let plan_id = match uuid::Uuid::parse_str(&plan_id_str) {
            Ok(id) => id,
            Err(_) => {
                return Ok(ToolResult::error(format!(
                    "Invalid plan_id: {}",
                    plan_id_str
                )))
            }
        };

        let mut registry = self.registry.lock().unwrap();
        let plan = match registry.get_plan_mut(plan_id) {
            Some(p) => p,
            None => {
                return Ok(ToolResult::error(format!(
                    "Plan not found: {}",
                    plan_id_str
                )));
            }
        };

        match plan.approve() {
            Ok(()) => {
                info!(plan_id = %plan_id, "Plan approved");
                Ok(
                    ToolResult::success(format!("Plan '{}' approved for execution", plan.title))
                        .with_metadata(serde_json::json!({
                            "plan_id": plan_id_str,
                            "title": plan.title,
                            "state": "Approved",
                        })),
                )
            }
            Err(e) => Ok(ToolResult::error(e.to_string())),
        }
    }
}

/// Tool to list all plans.
pub struct ListPlansTool {
    registry: SharedRegistry,
}

impl ListPlansTool {
    pub fn new(registry: SharedRegistry) -> Self {
        Self { registry }
    }
}

#[async_trait]
impl Tool for ListPlansTool {
    fn name(&self) -> &str {
        "list_plans"
    }

    fn description(&self) -> &str {
        "List all plans with their states and progress"
    }

    fn parameters(&self) -> Vec<ToolParam> {
        vec![]
    }

    async fn execute(&self, _params: HashMap<String, Value>) -> Result<ToolResult> {
        let registry = self.registry.lock().unwrap();
        let plans: Vec<Value> = registry
            .plans()
            .iter()
            .map(|p| {
                serde_json::json!({
                    "id": p.id.to_string(),
                    "title": p.title,
                    "state": format!("{:?}", p.state),
                    "step_count": p.steps.len(),
                    "progress": format!("{:.0}%", p.progress() * 100.0),
                })
            })
            .collect();

        let mode = registry.mode();
        drop(registry);

        let output = if plans.is_empty() {
            "No plans found.".to_string()
        } else {
            serde_json::to_string_pretty(&plans)
                .unwrap_or_else(|_| "Failed to serialize plans".to_string())
        };

        Ok(
            ToolResult::success(output).with_metadata(serde_json::json!({
                "plan_count": plans.len(),
                "mode": format!("{:?}", mode),
            })),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_registry() -> SharedRegistry {
        Arc::new(Mutex::new(PlanRegistry::new()))
    }

    #[tokio::test]
    async fn test_enter_plan_mode() {
        let registry = make_registry();
        let tool = EnterPlanModeTool::new(registry.clone());
        let result = tool.execute(HashMap::new()).await.unwrap();
        assert!(result.success);
        assert_eq!(registry.lock().unwrap().mode(), PlanMode::On);
    }

    #[tokio::test]
    async fn test_exit_plan_mode() {
        let registry = make_registry();
        registry.lock().unwrap().set_mode(PlanMode::On);
        let tool = ExitPlanModeTool::new(registry.clone());
        let result = tool.execute(HashMap::new()).await.unwrap();
        assert!(result.success);
        assert_eq!(registry.lock().unwrap().mode(), PlanMode::Off);
    }

    #[tokio::test]
    async fn test_create_plan() {
        let registry = make_registry();
        let tool = CreatePlanTool::new(registry.clone());
        let mut params = HashMap::new();
        params.insert("title".to_string(), Value::String("Test Plan".to_string()));
        params.insert(
            "description".to_string(),
            Value::String("A test plan".to_string()),
        );
        params.insert(
            "steps".to_string(),
            Value::Array(vec![
                Value::String("Step 1".to_string()),
                Value::String("Step 2".to_string()),
            ]),
        );

        let result = tool.execute(params).await.unwrap();
        assert!(result.success);
        assert_eq!(registry.lock().unwrap().plans().len(), 1);
    }

    #[tokio::test]
    async fn test_create_plan_missing_title() {
        let registry = make_registry();
        let tool = CreatePlanTool::new(registry);
        let mut params = HashMap::new();
        params.insert(
            "description".to_string(),
            Value::String("A test plan".to_string()),
        );

        let result = tool.execute(params).await.unwrap();
        assert!(!result.success);
    }

    #[tokio::test]
    async fn test_approve_plan() {
        let registry = make_registry();
        let create_tool = CreatePlanTool::new(registry.clone());
        let mut params = HashMap::new();
        params.insert("title".to_string(), Value::String("Plan".to_string()));
        params.insert("description".to_string(), Value::String("Desc".to_string()));
        let create_result = create_tool.execute(params).await.unwrap();
        let plan_id = create_result.metadata["plan_id"]
            .as_str()
            .unwrap()
            .to_string();

        let approve_tool = ApprovePlanTool::new(registry.clone());
        let mut approve_params = HashMap::new();
        approve_params.insert("plan_id".to_string(), Value::String(plan_id));
        let result = approve_tool.execute(approve_params).await.unwrap();
        assert!(result.success);
    }

    #[tokio::test]
    async fn test_approve_nonexistent_plan() {
        let registry = make_registry();
        let tool = ApprovePlanTool::new(registry);
        let mut params = HashMap::new();
        params.insert(
            "plan_id".to_string(),
            Value::String(uuid::Uuid::new_v4().to_string()),
        );
        let result = tool.execute(params).await.unwrap();
        assert!(!result.success);
    }

    #[tokio::test]
    async fn test_update_plan_step() {
        let registry = make_registry();
        let create_tool = CreatePlanTool::new(registry.clone());
        let mut params = HashMap::new();
        params.insert("title".to_string(), Value::String("Plan".to_string()));
        params.insert("description".to_string(), Value::String("Desc".to_string()));
        params.insert(
            "steps".to_string(),
            Value::Array(vec![Value::String("Step 1".to_string())]),
        );
        let create_result = create_tool.execute(params).await.unwrap();
        let plan_id = create_result.metadata["plan_id"]
            .as_str()
            .unwrap()
            .to_string();

        let update_tool = UpdatePlanStepTool::new(registry.clone());
        let mut update_params = HashMap::new();
        update_params.insert("plan_id".to_string(), Value::String(plan_id));
        update_params.insert("step_index".to_string(), Value::Number(0.into()));
        update_params.insert("action".to_string(), Value::String("start".to_string()));
        let result = update_tool.execute(update_params).await.unwrap();
        assert!(result.success);
    }

    #[tokio::test]
    async fn test_list_plans() {
        let registry = make_registry();
        let create_tool = CreatePlanTool::new(registry.clone());
        let mut params = HashMap::new();
        params.insert("title".to_string(), Value::String("Plan".to_string()));
        params.insert("description".to_string(), Value::String("Desc".to_string()));
        create_tool.execute(params).await.unwrap();

        let list_tool = ListPlansTool::new(registry.clone());
        let result = list_tool.execute(HashMap::new()).await.unwrap();
        assert!(result.success);
        assert_eq!(result.metadata["plan_count"], 1);
    }

    #[tokio::test]
    async fn test_list_empty_plans() {
        let registry = make_registry();
        let tool = ListPlansTool::new(registry);
        let result = tool.execute(HashMap::new()).await.unwrap();
        assert!(result.success);
        assert_eq!(result.metadata["plan_count"], 0);
    }

    #[tokio::test]
    async fn test_create_plan_with_detailed_steps() {
        let registry = make_registry();
        let tool = CreatePlanTool::new(registry.clone());
        let mut params = HashMap::new();
        params.insert("title".to_string(), Value::String("Plan".to_string()));
        params.insert("description".to_string(), Value::String("Desc".to_string()));
        params.insert(
            "steps".to_string(),
            Value::Array(vec![Value::Object(serde_json::Map::from_iter([
                (
                    "description".to_string(),
                    Value::String("Complex step".to_string()),
                ),
                (
                    "tools_needed".to_string(),
                    Value::Array(vec![Value::String("bash".to_string())]),
                ),
                (
                    "files_affected".to_string(),
                    Value::Array(vec![Value::String("src/main.rs".to_string())]),
                ),
            ]))]),
        );

        let result = tool.execute(params).await.unwrap();
        assert!(result.success);
        let registry = registry.lock().unwrap();
        let plan = &registry.plans()[0];
        assert_eq!(plan.steps[0].tools_needed, vec!["bash"]);
        assert_eq!(plan.steps[0].files_affected, vec!["src/main.rs"]);
    }
}
