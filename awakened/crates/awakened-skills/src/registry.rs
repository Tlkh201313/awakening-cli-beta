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
    pub async fn execute(
        &self,
        name: &str,
        ctx: &SkillContext,
    ) -> Result<SkillResult> {
        let skill = self
            .skills
            .get(name)
            .ok_or_else(|| SkillError::NotFound(name.to_string()))?;

        tracing::debug!("Executing skill: {}", name);
        skill.execute(ctx)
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
