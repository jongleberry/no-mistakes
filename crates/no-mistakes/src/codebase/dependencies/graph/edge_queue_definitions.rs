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

/// The definition files of each queue name. A file can define several queues,
/// and several files can name the same one.
fn queue_definition_files(
    root: &Path,
    files: &[PathBuf],
    facts: Option<&dyn TsFactLookup>,
    queue_files: &globset::GlobSet,
) -> HashMap<String, Vec<PathBuf>> {
    let mut name_to_files: HashMap<String, Vec<PathBuf>> = HashMap::new();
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
        let names = file_facts.queue_definitions.iter();
        for name in names.filter_map(|queue| queue.name.as_ref()) {
            let defined = name_to_files.entry(name.clone()).or_default();
            if !defined.contains(path) {
                defined.push(path.clone());
            }
        }
    }
    name_to_files
}
