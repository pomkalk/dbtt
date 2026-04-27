use std::time::{Duration, Instant};

pub const MAX_NOTIFICATIONS: usize = 5;
pub const DEFAULT_NOTIFICATION_TTL: Duration = Duration::from_secs(5);

#[derive(Debug, Clone)]
pub struct Notification {
    pub message: String,
    pub kind: NotificationKind,
    created_at: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationKind {
    Info,
    Error,
    #[allow(dead_code)]
    Warning,
    Success,
}

#[derive(Debug, Clone, Default)]
pub struct Notifications {
    history: Vec<Notification>,
}

impl Notifications {
    pub fn push(&mut self, message: impl Into<String>) {
        self.push_info(message);
    }

    pub fn push_info(&mut self, message: impl Into<String>) {
        self.history.push(Notification {
            message: message.into(),
            kind: NotificationKind::Info,
            created_at: Instant::now(),
        });
    }

    pub fn push_error(&mut self, message: impl Into<String>) {
        self.history.push(Notification {
            message: message.into(),
            kind: NotificationKind::Error,
            created_at: Instant::now(),
        });
    }

    #[allow(dead_code)]
    pub fn push_warning(&mut self, message: impl Into<String>) {
        self.history.push(Notification {
            message: message.into(),
            kind: NotificationKind::Warning,
            created_at: Instant::now(),
        });
    }

    pub fn push_success(&mut self, message: impl Into<String>) {
        self.history.push(Notification {
            message: message.into(),
            kind: NotificationKind::Success,
            created_at: Instant::now(),
        });
    }

    pub fn items(&self) -> Vec<&Notification> {
        let now = Instant::now();
        self.history
            .iter()
            .filter(|notification| {
                now.duration_since(notification.created_at) <= DEFAULT_NOTIFICATION_TTL
            })
            .rev()
            .take(MAX_NOTIFICATIONS)
            .collect()
    }

    pub fn history(&self) -> &[Notification] {
        &self.history
    }

    pub fn is_empty(&self) -> bool {
        self.items().is_empty()
    }
}
