mod conflicts;
mod enqueue;
#[doc(hidden)]
pub mod include_test_files;
#[doc(hidden)]
pub mod job_state;
mod parse;
mod patterns;
#[doc(hidden)]
pub mod retention;
mod scheduler;
#[doc(hidden)]
pub mod top;
mod wait;

use conflicts::{enqueue_same, list_conflict, queue_same, within, worker_same, Callee};
pub use enqueue::{EnqueueFactory, EnqueuePropertySelector, EnqueueSelector};
pub use include_test_files::QueueIncludeTestsConfig;
pub use job_state::JobStateAsRecordConfig;
pub use parse::{deserialize_factories, serialize_factories};
pub use patterns::QueueWaitPatterns;
pub use retention::{JobRetentionKey, UnboundedJobRetentionConfig};
pub use scheduler::JobSchedulerFactory;
#[cfg(any(test, debug_assertions, feature = "test-instrumentation"))]
#[doc(hidden)]
pub use top::allow_paths_test_hook;
pub use top::{QueueConfig, QueuesTopLevelConfig};
pub use wait::ProjectWaitScopes;

/// Queue factories and wrapper calls declared in `queues.factories`.
///
/// A bare list of names stays the queue-factory form: each name is a call whose
/// first argument is the queue name. The object form names the argument index
/// for queue, enqueue, worker, and job-scheduler wrappers separately.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QueueFactoryRoles {
    pub single_flight: std::collections::BTreeMap<String, Vec<String>>,
    pub queue: Vec<QueueNameFactory>,
    pub enqueue: Vec<EnqueueFactory>,
    pub worker: Vec<WorkerFactory>,
    pub job_scheduler: Vec<JobSchedulerFactory>,
    pub enqueue_and_wait: Vec<String>,
    pub enqueue_and_wait_patterns: QueueWaitPatterns,
    pub forbid_enqueue_and_wait_declarations: bool,
    /// Each project's `queues.waitScopes`, prefixed like other project globs.
    /// An empty scope list means every file of that project.
    pub wait_scopes: Vec<ProjectWaitScopes>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueNameFactory {
    pub callee: String,
    pub name: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerFactory {
    pub callee: String,
    pub name: usize,
    pub processor: usize,
}

impl QueueFactoryRoles {
    pub fn is_wait_wrapper(&self, name: &str) -> bool {
        self.enqueue_and_wait.iter().any(|item| item == name)
            || self.enqueue_and_wait_patterns.matches(name)
    }

    pub fn queue_names(&self) -> Vec<String> {
        let mut names = self
            .queue
            .iter()
            .map(|factory| factory.callee.clone())
            .collect::<Vec<_>>();
        names.sort();
        names.dedup();
        names
    }

    /// Copy each project's wait scopes onto the roles the extractor receives.
    pub fn with_project_wait_scopes_from<'a>(
        mut self,
        projects: impl IntoIterator<Item = (Option<&'a str>, &'a [String])>,
    ) -> Self {
        wait::attach(&mut self.wait_scopes, projects);
        self
    }

    /// Keep the first roles when `other` disagrees on an argument index.
    pub fn merge(&mut self, other: &Self) -> Result<(), String> {
        if let Some(message) = list_conflict(&self.queue, &other.queue, queue_same, "queue")
            .or_else(|| list_conflict(&self.enqueue, &other.enqueue, enqueue_same, "enqueue"))
            .or_else(|| list_conflict(&self.worker, &other.worker, worker_same, "worker"))
        {
            return Err(message);
        }
        scheduler::merge(&mut self.job_scheduler, &other.job_scheduler)?;
        self.queue.extend(other.queue.clone());
        self.enqueue.extend(other.enqueue.clone());
        self.worker.extend(other.worker.clone());
        self.enqueue_and_wait.extend(other.enqueue_and_wait.clone());
        self.enqueue_and_wait_patterns
            .merge(&other.enqueue_and_wait_patterns)?;
        self.forbid_enqueue_and_wait_declarations |= other.forbid_enqueue_and_wait_declarations;
        wait::merge(&mut self.wait_scopes, &other.wait_scopes);
        self.dedup_callees();
        Ok(())
    }

    pub fn conflicts(&self) -> Option<String> {
        within(&self.queue, queue_same, "queue")
            .or_else(|| within(&self.enqueue, enqueue_same, "enqueue"))
            .or_else(|| within(&self.worker, worker_same, "worker"))
            .or_else(|| scheduler::conflicts(&self.job_scheduler))
    }

    pub(super) fn dedup_callees(&mut self) {
        self.queue
            .sort_by(|left, right| left.callee.cmp(&right.callee));
        self.queue
            .dedup_by(|left, right| left.callee == right.callee);
        self.enqueue
            .sort_by(|left, right| left.callee.cmp(&right.callee));
        self.enqueue
            .dedup_by(|left, right| left.callee == right.callee);
        self.worker
            .sort_by(|left, right| left.callee.cmp(&right.callee));
        self.worker
            .dedup_by(|left, right| left.callee == right.callee);
        scheduler::dedup(&mut self.job_scheduler);
        self.enqueue_and_wait.sort();
        self.enqueue_and_wait.dedup();
        wait::dedup(&mut self.wait_scopes);
    }
}
