use super::{EnqueuePriority, JobOptionSite, LocalCheck, ProducerBinding};

/// Explicit retention belongs to the body. Only the invocation knows queue defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionSource {
    Direct,
    Body,
    Sender,
}

#[derive(Debug, Clone)]
pub enum Token {
    Argument(usize),
    Job(usize),
    Unknown,
}

#[derive(Debug, Clone)]
pub struct WrapperSite {
    pub library: Option<super::QueueLibrary>,
    pub tokens: Vec<Token>,
    pub target: Target,
    pub options: JobOptionSite,
    pub checks: Vec<LocalCheck>,
    pub worker_index: Option<usize>,
    pub raw_job: String,
    pub priority: EnqueuePriority,
    pub ordering_key: Option<super::OrderingKey>,
    pub dedup: bool,
    pub current_case: Option<crate::dedup_case::DedupCase>,
}

#[derive(Debug, Clone)]
pub struct Target {
    pub queue: Queue,
    pub job: Option<Name>,
}

#[derive(Debug, Clone)]
pub enum Queue {
    Unknown,
    Name(Name),
    Binding(ProducerBinding),
}

#[derive(Debug, Clone)]
pub enum Name {
    Literal(String),
    Import {
        local: String,
        property: Option<String>,
    },
}
