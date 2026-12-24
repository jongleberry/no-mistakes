/// The part of a queue-job id after `#`: `cleanup`, or `emails:cleanup` when the
/// node carries its queue name. Every printed or sorted id goes through here.
pub fn queue_job_label<'a>(queue: Option<&InternedStr>, job: &'a str) -> std::borrow::Cow<'a, str> {
    match queue {
        Some(queue) => format!("{}:{job}", &**queue).into(),
        None => job.into(),
    }
}

impl NodeId {
    /// This queue-job node as the one of `queue`. Other nodes stay as they are.
    fn on_queue(mut self, interner: &PathInterner, name: &str) -> Self {
        if let Self::QueueJob { queue, .. } = &mut self {
            *queue = Some(Box::new(InternedStr::new(interner.intern_str(name))));
        }
        self
    }
}

impl DepGraph {
    /// The job nodes of `file` that carry a queue name and that `label` names:
    /// a job name means its node on each queue, `queue:job` means one of them.
    pub(crate) fn named_queue_jobs(&self, file: &Path, label: &str) -> Vec<NodeId> {
        let file = intern_node_path(file);
        let nodes = self.traversal_edges().reverse().keys();
        let mut found: Vec<NodeId> = nodes
            .filter(|node| match node {
                NodeId::QueueJob {
                    queue_file,
                    job,
                    queue: Some(queue),
                } => {
                    queue_file.as_ref() == file.as_ref()
                        && (&**job == label || queue_job_label(Some(queue), job) == label)
                }
                _ => false,
            })
            .cloned()
            .collect();
        found.sort();
        found
    }
}
