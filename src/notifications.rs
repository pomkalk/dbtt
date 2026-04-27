pub const MAX_NOTIFICATIONS: usize = 5;

#[derive(Debug, Clone)]
pub struct Notification {
    pub message: String,
    pub kind: NotificationKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationKind {
    Info,
    Error,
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
        });
    }

    pub fn push_error(&mut self, message: impl Into<String>) {
        self.history.push(Notification {
            message: message.into(),
            kind: NotificationKind::Error,
        });
    }

    pub fn items(&self) -> &[Notification] {
        let start = self.history.len().saturating_sub(MAX_NOTIFICATIONS);
        &self.history[start..]
    }

    pub fn history(&self) -> &[Notification] {
        &self.history
    }

    pub fn is_empty(&self) -> bool {
        self.history.is_empty()
    }
}
