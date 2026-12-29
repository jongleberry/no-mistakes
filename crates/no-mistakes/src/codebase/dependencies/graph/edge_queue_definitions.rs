/// A typed relationship produced by the dashboard queue semantics.
///
/// This stays separate from `queue::RelationshipEdge`: dashboard analysis only
/// exposes jobs that have both an enqueue site and a matching worker, whereas
/// project queue analysis reports its own broader producer/worker model.
#[derive(Clone, Debug, Eq, PartialEq)]
struct DashboardQueueRelationship {
    from: NodeId,
    to: NodeId,
    kind: EdgeKind,
}

impl DashboardQueueRelationship {
    fn new(from: NodeId, to: NodeId, kind: EdgeKind) -> Self {
        Self { from, to, kind }
    }

    fn into_edge(self) -> Edge {
        (self.from, self.to, self.kind)
    }
}

/// The queues that the definition files create.
#[derive(Default)]
struct QueueDefinitions<'f> {
    /// The definition files of each queue name. Several files can name the same
    /// queue.
    files_by_name: FxHashMap<&'f str, Vec<&'f Path>>,
    by_file: FxHashMap<&'f Path, &'f [crate::codebase::ts_queues::factory::QueueDefinition]>,
}

impl<'f> QueueDefinitions<'f> {
    fn collect(
        root: &Path,
        files: &'f [PathBuf],
        facts: Option<&'f dyn TsFactLookup>,
        queue_files: &globset::GlobSet,
    ) -> Self {
        let mut definitions = Self::default();
        for path in files {
            let rel = path
                .strip_prefix(root)
                .expect("queue files are rooted under the graph root");
            if !queue_files.is_match(rel) {
                continue;
            }
            let Some(file_facts) = facts.and_then(|facts| facts.get_ts_facts(path)) else {
                continue;
            };
            let queues = file_facts.queue_definitions.as_slice();
            for name in queues.iter().filter_map(|queue| queue.name.as_deref()) {
                let defined = definitions.files_by_name.entry(name).or_default();
                if !defined.contains(&path.as_path()) {
                    defined.push(path);
                }
                definitions.by_file.insert(path, queues);
            }
        }
        definitions
    }

    /// The names of the queues that an import of `exported` from `file` can be.
    /// Every queue of the file, when the import does not show which one it is: a
    /// wrong edge costs less than a missing one. None when it shows a queue
    /// whose name cannot be read, because no worker can be matched to that.
    fn imported(&self, file: &Path, exported: Option<&str>) -> Vec<&'f str> {
        let queues = self.by_file.get(file).copied().unwrap_or_default();
        // A wrapped queue has no name at all: the call can give any queue.
        let shown = queues.iter().find(|queue| {
            let mut names = queue.exported.iter();
            queue.name.is_some() && names.any(|name| Some(name.as_str()) == exported)
        });
        let candidates = shown.map_or(queues, std::slice::from_ref);
        candidates
            .iter()
            .filter_map(|queue| queue.name.as_deref())
            .filter(|name| *name != crate::codebase::ts_queues::factory::UNKNOWN_QUEUE_NAME)
            .collect()
    }
}
