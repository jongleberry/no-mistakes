include!("edge_queue_relationships.rs");

/// The queues that the queue-definition files declare.
#[derive(Default)]
struct QueueDefs {
    /// Queue name to the file that declares it.
    by_name: HashMap<String, PathBuf>,
    /// File to its `(declared binding, queue name)` pairs. A queue that is not
    /// bound at the top level has no binding.
    by_file: HashMap<PathBuf, Vec<(Option<String>, String)>>,
}

impl QueueDefs {
    fn add(&mut self, path: &Path, facts: &TsFileFacts) {
        if facts.queue_create_line.is_none() {
            return;
        }
        let mut queues: Vec<(Option<String>, String)> = facts
            .queue_bindings
            .iter()
            .map(|(binding, name)| (Some(binding.clone()), name.clone()))
            .collect();
        if let Some(first) = &facts.queue_name {
            if !queues.iter().any(|(_, name)| name == first) {
                queues.push((None, first.clone()));
            }
        }
        if queues.is_empty() {
            return;
        }
        for (_, name) in &queues {
            self.by_name.insert(name.clone(), path.to_path_buf());
        }
        self.by_file.insert(path.to_path_buf(), queues);
    }

    /// The queues that an import of `exported` from `file` may be: the one the
    /// file declares under that name, or all of them when it declares none so.
    fn imported(&self, file: &Path, exported: Option<&str>) -> Vec<&str> {
        let queues = self.by_file.get(file).map(Vec::as_slice).unwrap_or_default();
        let declared = queues
            .iter()
            .filter(|(binding, _)| binding.is_some() && binding.as_deref() == exported);
        let mut names: Vec<&str> = declared.map(|(_, name)| name.as_str()).collect();
        if names.is_empty() {
            names = queues.iter().map(|(_, name)| name.as_str()).collect();
        }
        names
    }
}
