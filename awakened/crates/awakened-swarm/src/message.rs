use crate::SwarmError;
use crate::SwarmResult;
use async_channel::{Receiver, Sender};
use std::collections::HashMap;
use std::path::PathBuf;
use tracing::{debug, info, warn};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub enum SwarmMessage {
    DirectMessage {
        from: Uuid,
        to: Uuid,
        content: String,
    },
    RepoBroadcast {
        from: Uuid,
        content: String,
    },
    GlobalBroadcast {
        from: Uuid,
        content: String,
    },
    FileChangeNotification {
        file: PathBuf,
        editor: Uuid,
        diff: String,
    },
    PlanUpdate {
        plan_id: String,
        task_id: String,
        status: String,
    },
    LifecycleEvent {
        agent_id: Uuid,
        event: String,
    },
}

#[derive(Default)]
pub struct MessageBus {
    queues: HashMap<Uuid, Sender<SwarmMessage>>,
}

impl MessageBus {
    pub fn new() -> Self {
        info!("Creating new message bus");
        Self::default()
    }

    pub fn register(&mut self, agent_id: Uuid) -> Receiver<SwarmMessage> {
        info!(agent_id = %agent_id, "Registering agent on message bus");
        let (sender, receiver) = async_channel::unbounded();
        self.queues.insert(agent_id, sender);
        receiver
    }

    pub fn unregister(&mut self, agent_id: Uuid) {
        info!(agent_id = %agent_id, "Unregistering agent from message bus");
        self.queues.remove(&agent_id);
    }

    pub fn send_direct(&self, from: Uuid, to: Uuid, content: String) -> SwarmResult<()> {
        debug!(from = %from, to = %to, "Sending direct message");
        if let Some(sender) = self.queues.get(&to) {
            let msg = SwarmMessage::DirectMessage { from, to, content };
            sender
                .try_send(msg)
                .map_err(|e| SwarmError::MessageDeliveryFailed(e.to_string()))?;
            Ok(())
        } else {
            warn!(to = %to, "Direct message delivery failed: agent not registered");
            Err(SwarmError::MessageDeliveryFailed(format!(
                "Agent {} not registered",
                to
            )))
        }
    }

    pub fn broadcast_repo(
        &self,
        from: Uuid,
        swarm_agents: &[Uuid],
        content: String,
    ) -> SwarmResult<()> {
        debug!(from = %from, agent_count = swarm_agents.len(), "Broadcasting repo message");
        let msg = SwarmMessage::RepoBroadcast {
            from,
            content: content.clone(),
        };

        for agent_id in swarm_agents {
            if *agent_id == from {
                continue;
            }
            if let Some(sender) = self.queues.get(agent_id) {
                if let Err(e) = sender.try_send(msg.clone()) {
                    warn!(agent_id = %agent_id, error = %e, "Failed to deliver repo broadcast");
                }
            }
        }

        Ok(())
    }

    pub fn broadcast_global(&self, from: Uuid, content: String) -> SwarmResult<()> {
        debug!(from = %from, "Broadcasting global message");
        let msg = SwarmMessage::GlobalBroadcast {
            from,
            content: content.clone(),
        };

        for (agent_id, sender) in &self.queues {
            if *agent_id == from {
                continue;
            }
            if let Err(e) = sender.try_send(msg.clone()) {
                warn!(agent_id = %agent_id, error = %e, "Failed to deliver global broadcast");
            }
        }

        Ok(())
    }

    pub fn notify_file_change(
        &self,
        editor: Uuid,
        targets: Vec<Uuid>,
        file: PathBuf,
        diff: String,
    ) -> SwarmResult<()> {
        debug!(editor = %editor, targets = ?targets, file = ?file, "Notifying file change");
        let msg = SwarmMessage::FileChangeNotification {
            file: file.clone(),
            editor,
            diff: diff.clone(),
        };

        for target in &targets {
            if let Some(sender) = self.queues.get(target) {
                if let Err(e) = sender.try_send(msg.clone()) {
                    warn!(target = %target, error = %e, "Failed to deliver file change notification");
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_register_and_send_direct() {
        let mut bus = MessageBus::new();
        let agent1 = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        let agent2 = Uuid::parse_str("00000000-0000-0000-0000-000000000002").unwrap();

        let _rx1 = bus.register(agent1);
        let rx2 = bus.register(agent2);

        bus.send_direct(agent1, agent2, "hello".to_string())
            .unwrap();

        let msg = rx2.try_recv().unwrap();
        match msg {
            SwarmMessage::DirectMessage { from, to, content } => {
                assert_eq!(from, agent1);
                assert_eq!(to, agent2);
                assert_eq!(content, "hello");
            }
            _ => panic!("Expected DirectMessage"),
        }
    }

    #[test]
    fn test_unregister() {
        let mut bus = MessageBus::new();
        let agent1 = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        bus.register(agent1);
        bus.unregister(agent1);
        let agent2 = Uuid::parse_str("00000000-0000-0000-0000-000000000002").unwrap();
        assert!(bus
            .send_direct(agent1, agent2, "hello".to_string())
            .is_err());
    }

    #[test]
    fn test_broadcast_repo() {
        let mut bus = MessageBus::new();
        let agent1 = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        let agent2 = Uuid::parse_str("00000000-0000-0000-0000-000000000002").unwrap();
        let agent3 = Uuid::parse_str("00000000-0000-0000-0000-000000000003").unwrap();

        let rx1 = bus.register(agent1);
        let rx2 = bus.register(agent2);
        let rx3 = bus.register(agent3);

        let agents = vec![agent1, agent2, agent3];
        bus.broadcast_repo(agent1, &agents, "repo update".to_string())
            .unwrap();

        // Sender (agent1) should not receive its own broadcast
        assert!(rx1.try_recv().is_err());

        // Other agents should receive
        let msg2 = rx2.try_recv().unwrap();
        match msg2 {
            SwarmMessage::RepoBroadcast { from, content } => {
                assert_eq!(from, agent1);
                assert_eq!(content, "repo update");
            }
            _ => panic!("Expected RepoBroadcast"),
        }

        let msg3 = rx3.try_recv().unwrap();
        match msg3 {
            SwarmMessage::RepoBroadcast { from, .. } => {
                assert_eq!(from, agent1);
            }
            _ => panic!("Expected RepoBroadcast"),
        }
    }

    #[test]
    fn test_broadcast_global() {
        let mut bus = MessageBus::new();
        let agent1 = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        let agent2 = Uuid::parse_str("00000000-0000-0000-0000-000000000002").unwrap();

        let rx1 = bus.register(agent1);
        let rx2 = bus.register(agent2);

        bus.broadcast_global(agent1, "global msg".to_string())
            .unwrap();

        // Sender should not receive
        assert!(rx1.try_recv().is_err());

        // Others should receive
        let msg = rx2.try_recv().unwrap();
        match msg {
            SwarmMessage::GlobalBroadcast { from, content } => {
                assert_eq!(from, agent1);
                assert_eq!(content, "global msg");
            }
            _ => panic!("Expected GlobalBroadcast"),
        }
    }

    #[test]
    fn test_notify_file_change() {
        let mut bus = MessageBus::new();
        let editor = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        let target = Uuid::parse_str("00000000-0000-0000-0000-000000000002").unwrap();

        let _rx_editor = bus.register(editor);
        let rx_target = bus.register(target);

        let file = PathBuf::from("src/main.rs");
        bus.notify_file_change(
            editor,
            vec![target],
            file.clone(),
            "+line1\n-line2".to_string(),
        )
        .unwrap();

        let msg = rx_target.try_recv().unwrap();
        match msg {
            SwarmMessage::FileChangeNotification {
                file: f,
                editor: e,
                diff,
            } => {
                assert_eq!(f, file);
                assert_eq!(e, editor);
                assert_eq!(diff, "+line1\n-line2");
            }
            _ => panic!("Expected FileChangeNotification"),
        }
    }

    #[test]
    fn test_send_to_unregistered_fails() {
        let mut bus = MessageBus::new();
        let agent1 = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        let agent2 = Uuid::parse_str("00000000-0000-0000-0000-000000000002").unwrap();

        bus.register(agent1);
        // agent2 not registered
        assert!(bus
            .send_direct(agent1, agent2, "hello".to_string())
            .is_err());
    }
}
