use anyhow::{Context, Result};
use std::collections::HashMap;

use crate::skill::{SkillContext, SkillError, SkillResult};
use crate::Skill;

/// Registry for managing available skills
pub struct SkillRegistry {
    skills: HashMap<String, Box<dyn Skill>>,
    active_skills: Vec<String>,
}

impl SkillRegistry {
    pub fn new() -> Self {
        Self {
            skills: HashMap::new(),
            active_skills: Vec::new(),
        }
    }

    /// Register a new skill
    pub fn register(&mut self, skill: Box<dyn Skill>) {
        let name = skill.name().to_string();
        tracing::info!("Registering skill: {}", name);
        self.skills.insert(name, skill);
    }

    /// Register multiple skills
    pub fn register_many(&mut self, skills: Vec<Box<dyn Skill>>) {
        for skill in skills {
            self.register(skill);
        }
    }

    /// Get a skill by name
    pub fn get(&self, name: &str) -> Option<&dyn Skill> {
        self.skills.get(name).map(|s| s.as_ref())
    }

    /// Activate a skill
    pub async fn activate(&mut self, name: &str, ctx: &SkillContext) -> Result<()> {
        if self.active_skills.contains(&name.to_string()) {
            return Err(SkillError::AlreadyActive(name.to_string()).into());
        }

        let skill = self
            .skills
            .get(name)
            .ok_or_else(|| SkillError::NotFound(name.to_string()))?;

        tracing::info!("Activating skill: {}", name);
        skill.activate(ctx).await?;
        self.active_skills.push(name.to_string());
        Ok(())
    }

    /// Execute a skill
    pub async fn execute(&self, name: &str, ctx: &SkillContext) -> Result<SkillResult> {
        let skill = self
            .skills
            .get(name)
            .ok_or_else(|| SkillError::NotFound(name.to_string()))?;

        tracing::debug!("Executing skill: {}", name);
        skill
            .execute(ctx)
            .await
            .with_context(|| format!("Skill execution failed: {}", name))
    }

    /// Auto-activate skills that match the input
    pub async fn auto_activate(&mut self, ctx: &SkillContext) -> Result<Vec<String>> {
        let mut activated = Vec::new();

        for (name, skill) in &self.skills {
            if !self.active_skills.contains(name) && skill.should_activate(&ctx.input) {
                if let Ok(()) = skill.activate(ctx).await {
                    self.active_skills.push(name.clone());
                    activated.push(name.clone());
                    tracing::info!("Auto-activated skill: {}", name);
                }
            }
        }

        Ok(activated)
    }

    /// List all registered skills
    pub fn list(&self) -> Vec<&dyn Skill> {
        self.skills.values().map(|s| s.as_ref()).collect()
    }

    /// List active skills
    pub fn active_skills(&self) -> &[String] {
        &self.active_skills
    }

    /// Deactivate a skill
    pub fn deactivate(&mut self, name: &str) -> bool {
        if let Some(idx) = self.active_skills.iter().position(|s| s == name) {
            self.active_skills.remove(idx);
            true
        } else {
            false
        }
    }

    /// Get skill names
    pub fn names(&self) -> Vec<String> {
        self.skills.keys().cloned().collect()
    }

    /// Check if a skill is registered
    pub fn contains(&self, name: &str) -> bool {
        self.skills.contains_key(name)
    }

    /// Get the count of registered skills
    pub fn len(&self) -> usize {
        self.skills.len()
    }

    pub fn is_empty(&self) -> bool {
        self.skills.is_empty()
    }
}

impl Default for SkillRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skill::SkillContext;
    use anyhow::Result;

    #[derive(Debug)]
    struct DummySkill {
        name: String,
        should: bool,
    }

    #[async_trait::async_trait]
    impl Skill for DummySkill {
        fn name(&self) -> &str {
            &self.name
        }
        fn description(&self) -> &str {
            "dummy"
        }
        async fn activate(&self, _ctx: &SkillContext) -> Result<()> {
            Ok(())
        }
        async fn execute(&self, _ctx: &SkillContext) -> Result<SkillResult> {
            Ok(SkillResult::success("done"))
        }
        fn should_activate(&self, _input: &str) -> bool {
            self.should
        }
    }

    fn dummy(name: &str) -> Box<dyn Skill> {
        Box::new(DummySkill {
            name: name.to_string(),
            should: false,
        })
    }

    fn auto_dummy(name: &str) -> Box<dyn Skill> {
        Box::new(DummySkill {
            name: name.to_string(),
            should: true,
        })
    }

    #[test]
    fn test_new_registry_is_empty() {
        let reg = SkillRegistry::new();
        assert!(reg.is_empty());
        assert_eq!(reg.len(), 0);
    }

    #[test]
    fn test_register_skill() {
        let mut reg = SkillRegistry::new();
        reg.register(dummy("s1"));
        assert!(!reg.is_empty());
        assert_eq!(reg.len(), 1);
        assert!(reg.contains("s1"));
    }

    #[test]
    fn test_register_many() {
        let mut reg = SkillRegistry::new();
        reg.register_many(vec![dummy("a"), dummy("b")]);
        assert_eq!(reg.len(), 2);
    }

    #[test]
    fn test_get_skill() {
        let mut reg = SkillRegistry::new();
        reg.register(dummy("s1"));
        let s = reg.get("s1").unwrap();
        assert_eq!(s.name(), "s1");
        assert!(reg.get("missing").is_none());
    }

    #[tokio::test]
    async fn test_activate_skill() {
        let mut reg = SkillRegistry::new();
        reg.register(dummy("s1"));
        let ctx = SkillContext::new("sid".to_string(), "in".to_string());
        reg.activate("s1", &ctx).await.unwrap();
        assert!(reg.active_skills().contains(&"s1".to_string()));
    }

    #[tokio::test]
    async fn test_activate_not_found() {
        let mut reg = SkillRegistry::new();
        let ctx = SkillContext::new("sid".to_string(), "in".to_string());
        let err = reg.activate("missing", &ctx).await.unwrap_err();
        assert!(err.to_string().contains("not found"));
    }

    #[tokio::test]
    async fn test_activate_already_active() {
        let mut reg = SkillRegistry::new();
        reg.register(dummy("s1"));
        let ctx = SkillContext::new("sid".to_string(), "in".to_string());
        reg.activate("s1", &ctx).await.unwrap();
        let err = reg.activate("s1", &ctx).await.unwrap_err();
        assert!(err.to_string().contains("already active"));
    }

    #[tokio::test]
    async fn test_execute_skill() {
        let mut reg = SkillRegistry::new();
        reg.register(dummy("s1"));
        let ctx = SkillContext::new("sid".to_string(), "in".to_string());
        let result = reg.execute("s1", &ctx).await.unwrap();
        assert!(result.success);
        assert_eq!(result.output, "done");
    }

    #[tokio::test]
    async fn test_execute_not_found() {
        let reg = SkillRegistry::new();
        let ctx = SkillContext::new("sid".to_string(), "in".to_string());
        let err = reg.execute("missing", &ctx).await.unwrap_err();
        assert!(err.to_string().contains("not found"));
    }

    #[tokio::test]
    async fn test_auto_activate() {
        let mut reg = SkillRegistry::new();
        reg.register(auto_dummy("auto1"));
        reg.register(dummy("manual1"));
        let ctx = SkillContext::new("sid".to_string(), "trigger".to_string());
        let activated = reg.auto_activate(&ctx).await.unwrap();
        assert_eq!(activated.len(), 1);
        assert!(activated.contains(&"auto1".to_string()));
        assert!(!reg.active_skills().contains(&"manual1".to_string()));
    }

    #[tokio::test]
    async fn test_auto_activate_skips_already_active() {
        let mut reg = SkillRegistry::new();
        reg.register(auto_dummy("auto1"));
        let ctx = SkillContext::new("sid".to_string(), "trigger".to_string());
        reg.auto_activate(&ctx).await.unwrap();
        let activated = reg.auto_activate(&ctx).await.unwrap();
        assert!(activated.is_empty());
    }

    #[test]
    fn test_list_skills() {
        let mut reg = SkillRegistry::new();
        reg.register(dummy("a"));
        reg.register(dummy("b"));
        let list = reg.list();
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn test_deactivate_skill() {
        let mut reg = SkillRegistry::new();
        reg.register(dummy("s1"));
        // Manually insert into active_skills
        reg.active_skills.push("s1".to_string());
        assert!(reg.deactivate("s1"));
        assert!(!reg.active_skills().contains(&"s1".to_string()));
        assert!(!reg.deactivate("s1")); // already gone
    }

    #[test]
    fn test_names() {
        let mut reg = SkillRegistry::new();
        reg.register(dummy("z"));
        reg.register(dummy("a"));
        let names = reg.names();
        assert!(names.contains(&"a".to_string()));
        assert!(names.contains(&"z".to_string()));
    }

    #[test]
    fn test_default_registry() {
        let reg: SkillRegistry = Default::default();
        assert!(reg.is_empty());
    }
}
