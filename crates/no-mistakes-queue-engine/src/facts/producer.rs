use super::{EnqueuePriority, OrderingKey};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct ProducerSite {
    pub file: PathBuf,
    pub line: usize,
    pub binding: ProducerBinding,
    pub job: Option<String>,
    /// Local name of an imported string constant used as the job name.
    pub job_import: Option<String>,
    pub raw_job: Option<String>,
    /// Index of the worker (factory, `new Worker` or class) whose processor enqueues this.
    pub worker_index: Option<usize>,
    /// Ordering key for concurrency one. Templates retain their static parts.
    pub ordering_key: Option<OrderingKey>,
    /// The add reuses the active job's dedup id or job id. Judged after queue resolution.
    pub self_dedup: bool,
    pub dedup_case: Option<crate::dedup_case::DedupCase>,
    /// Byte offset shared by the alternative templates of one scheduler call.
    pub scheduler_start: Option<u32>,
    pub glide_only: bool,
    pub broadcast_publish: bool,
    pub possible: bool,
    /// Only the job name is uncertain. The queue stays certain for queue-wide checks.
    pub job_possible: bool,
    /// Static `priority` on this enqueue. `Dynamic` makes the queue abstain.
    pub priority: EnqueuePriority,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProducerBinding {
    Unknown,
    Named(String),
    Local(u32),
    Flow(String),
    QueueName(String),
}

#[derive(Debug, Clone)]
pub enum LocalQueue {
    Known(String),
    ImportedName(String),
    ImportedQueue(String),
}

#[derive(Debug, Clone)]
pub enum JobIdQueue {
    Named(ProducerBinding),
    Namespace { source: String, exported: String },
}
