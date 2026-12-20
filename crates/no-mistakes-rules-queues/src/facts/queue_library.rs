#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueLibrary {
    BullMq,
    GlideMq,
}

impl QueueLibrary {
    pub fn source(source: &str) -> Option<Self> {
        match source {
            "bullmq" => Some(Self::BullMq),
            "glide-mq" => Some(Self::GlideMq),
            _ => None,
        }
    }
}
