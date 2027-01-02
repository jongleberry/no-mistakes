pub use crate::codebase::ts_source::SKIP_DIRS;

include!("types_file_node.rs");

/// A node in the dependency graph: a source file, external module, or virtual node.
///
/// File paths are interned as [`FileNode`] (integer hash + `Arc<Path>`) and
/// symbol/job/module names as [`InternedStr`] so cloning a `NodeId` does not
/// copy those bytes. Construct with `NodeId::file` / `symbol` / `module` / …;
/// keep matching `NodeId::File(path)` and `NodeId::Symbol { file, .. }`.
#[derive(Debug, Clone, PartialOrd, Ord)]
pub enum NodeId {
    File(FileNode),
    Symbol {
        file: FileNode,
        symbol: InternedStr,
        callable_id: Option<crate::codebase::dependencies::extract::CallableId>,
    },
    Module(InternedStr),
    QueueJob {
        queue_file: FileNode,
        job: InternedStr,
        /// The queue name, set only when two or more queues of `queue_file`
        /// each add and handle a job of this name. Boxed: it is rare, and inline
        /// it would make every node of the graph larger.
        queue: Option<Box<InternedStr>>,
    },
    WorkflowJob {
        workflow_file: FileNode,
        job: InternedStr,
    },
    WorkflowStep {
        workflow_file: FileNode,
        job: InternedStr,
        step: usize,
    },
    TrpcProcedure {
        router_file: FileNode,
        procedure: InternedStr,
    },
}

include!("types_node_id.rs");

include!("queue_job_identity.rs");

impl NodeId {
    pub fn as_file(&self) -> Option<&Path> {
        match self {
            NodeId::File(p) => Some(p.as_ref()),
            NodeId::Symbol { file, .. } => Some(file.as_ref()),
            NodeId::Module(_) | NodeId::QueueJob { .. } | NodeId::TrpcProcedure { .. } => None,
            NodeId::WorkflowJob { .. } | NodeId::WorkflowStep { .. } => None,
        }
    }

    /// The declaration file and display scope of a symbol node.
    pub fn as_symbol(&self) -> Option<(&Path, &str)> {
        match self {
            NodeId::Symbol { file, symbol, .. } => Some((file.as_ref(), &**symbol)),
            _ => None,
        }
    }

    fn is_in_file_universe(&self, universe: &crate::fx::PathSet) -> bool {
        match self {
            Self::File(path) | Self::Symbol { file: path, .. } => universe.contains(path.as_ref()),
            Self::Module(_) => true,
            Self::QueueJob { queue_file, .. } => universe.contains(queue_file.as_ref()),
            Self::TrpcProcedure { router_file, .. } => universe.contains(router_file.as_ref()),
            Self::WorkflowJob { workflow_file, .. } | Self::WorkflowStep { workflow_file, .. } => {
                universe.contains(workflow_file.as_ref())
            }
        }
    }

    pub fn display_name(&self, root: &Path) -> String {
        match self {
            NodeId::File(p) => {
                let rel = p.strip_prefix(root).unwrap_or(p);
                rel.display().to_string()
            }
            NodeId::Symbol { file, symbol, .. } => {
                let rel = file.strip_prefix(root).unwrap_or(file);
                format!("{}#{symbol}", rel.display())
            }
            NodeId::Module(specifier) => specifier.to_string(),
            NodeId::QueueJob {
                queue_file,
                job,
                queue,
            } => {
                let rel = queue_file.strip_prefix(root).unwrap_or(queue_file.as_ref());
                format!("{}#{}", rel.display(), queue_job_label(queue.as_deref(), job))
            }
            NodeId::WorkflowJob { workflow_file, job } => {
                let rel = workflow_file
                    .strip_prefix(root)
                    .unwrap_or(workflow_file.as_ref());
                format!("{}#job:{job}", rel.display())
            }
            NodeId::WorkflowStep {
                workflow_file,
                job,
                step,
            } => {
                let rel = workflow_file
                    .strip_prefix(root)
                    .unwrap_or(workflow_file.as_ref());
                format!("{}#job:{job}/step:{step}", rel.display())
            }
            NodeId::TrpcProcedure {
                router_file,
                procedure,
            } => {
                let rel = router_file
                    .strip_prefix(root)
                    .unwrap_or(router_file.as_ref());
                format!("{}#procedure:{procedure}", rel.display())
            }
        }
    }
}

include!("types_edges.rs");
include!("types_roles.rs");

#[derive(Debug, Clone, PartialEq)]
pub struct NodeEntry {
    pub node: NodeId,
    pub depth: usize,
    pub via: Vec<EdgeKind>,
    pub roles: ImportRoles,
    pub uncertain: bool,
}

pub type DepNeighbors<'a> = crate::edge_index::EdgeNeighbors<'a, NodeId, EdgeKind>;
type EdgeMap = FxHashMap<NodeId, Vec<(NodeId, EdgeKind)>>;
pub(crate) type Edge = (NodeId, NodeId, EdgeKind);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ResourceCallSite {
    pub(crate) url_start: Option<u32>,
    pub call_kind: String,
    pub line: usize,
}

impl PartialOrd for ResourceCallSite {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ResourceCallSite {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.line, &self.call_kind, self.url_start).cmp(&(other.line, &other.call_kind, other.url_start))
    }
}

type ResourceEdgeDetails = crate::fx::FxHashMap<(PathBuf, PathBuf), Vec<ResourceCallSite>>;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ResourceGraphDiagnostic {
    pub consumer: PathBuf,
    pub kind: crate::codebase::ts_resources::ResourceDiagnosticKind,
    pub line: usize,
    /// Only a closure at module level, such as a test body, makes this read.
    pub module_closure: bool,
}

type ParsedImports<'a> = Vec<(
    &'a PathBuf,
    &'a crate::codebase::ts_source::facts::TsFileFacts,
    HashSet<crate::codebase::dependencies::extract::CallableId>,
)>;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod interned_identity_tests;
