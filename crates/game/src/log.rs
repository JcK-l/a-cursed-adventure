#[derive(Clone, Debug, Default)]
pub struct MessageLog {
    entries: Vec<String>,
}

impl MessageLog {
    pub fn push(&mut self, message: impl Into<String>) {
        self.entries.push(message.into());
    }

    pub fn recent(&self, count: usize) -> Vec<&str> {
        let len = self.entries.len();
        let start = len.saturating_sub(count);

        self.entries[start..].iter().map(String::as_str).collect()
    }
}
