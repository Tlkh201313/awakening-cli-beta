use serde::{Deserialize, Serialize};

/// Plan mode state controlling execution behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PlanMode {
    #[default]
    Off,
    On,
    Review,
}

impl PlanMode {
    pub fn is_read_only(&self) -> bool {
        matches!(self, PlanMode::On | PlanMode::Review)
    }

    pub fn is_active(&self) -> bool {
        matches!(self, PlanMode::On | PlanMode::Review)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_mode_is_off() {
        let mode = PlanMode::default();
        assert_eq!(mode, PlanMode::Off);
    }

    #[test]
    fn test_is_read_only() {
        assert!(!PlanMode::Off.is_read_only());
        assert!(PlanMode::On.is_read_only());
        assert!(PlanMode::Review.is_read_only());
    }

    #[test]
    fn test_is_active() {
        assert!(!PlanMode::Off.is_active());
        assert!(PlanMode::On.is_active());
        assert!(PlanMode::Review.is_active());
    }

    #[test]
    fn test_serialize_deserialize() {
        let mode = PlanMode::On;
        let serialized = serde_json::to_string(&mode).unwrap();
        let deserialized: PlanMode = serde_json::from_str(&serialized).unwrap();
        assert_eq!(mode, deserialized);
    }
}
