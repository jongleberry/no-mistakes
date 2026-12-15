use super::*;
pub use crate::sql_cross_file::prepared::Edge as EdgeKind;
#[derive(Hash, Eq, PartialEq, Clone)]
pub enum NodeId {
    File(PathBuf),
    Module(String),
    Other,
}

impl NodeId {
    pub fn file(path: impl AsRef<Path>) -> Self {
        Self::File(path.as_ref().to_owned())
    }
    pub fn module(name: &str) -> Self {
        Self::Module(name.into())
    }
}

type Edges = HashMap<NodeId, Vec<(NodeId, EdgeKind)>>;
#[derive(Default)]
pub struct DepGraph {
    edges: Edges,
    calls: HashMap<PathBuf, Vec<LocalCall>>,
    unique: HashMap<PathBuf, Vec<(u32, CallableId)>>,
    types: HashMap<(PathBuf, String), (PathBuf, String)>,
}

pub fn from_typed_maps(edges: Edges) -> DepGraph {
    DepGraph {
        edges,
        ..Default::default()
    }
}

impl Graph for DepGraph {
    fn dependencies(&self, file: &Path) -> Option<Dependencies<'_>> {
        Some(Box::new(self.edges.get(&NodeId::file(file))?.iter().map(
            |(node, edge)| {
                let target = match node {
                    NodeId::File(path) => Target::File(path),
                    NodeId::Module(name) => Target::Module(name),
                    NodeId::Other => Target::Other,
                };
                (target, *edge)
            },
        )))
    }
    fn unique_call(&self, file: &Path, offset: u32) -> Option<(&Path, &CallableId)> {
        let (path, calls) = self.unique.get_key_value(file)?;
        let mut matching = calls.iter().filter(|call| call.0 == offset);
        let call = matching.next()?;
        matching.next().is_none().then_some((path, &call.1))
    }
    fn local_calls(&self, file: &Path, visit: &mut dyn FnMut(u32, Option<CallableId>, CallableId)) {
        for &(offset, caller, target) in self.calls.get(file).into_iter().flatten() {
            visit(offset, caller, target);
        }
    }
    fn imported_type(&self, file: &Path, name: &str) -> Option<(PathBuf, String)> {
        self.types.get(&(file.to_owned(), name.into())).cloned()
    }
}

type LocalCall = (u32, Option<CallableId>, CallableId);

// Recorded from the core graph on the saved TS fixtures. Keep the exact offsets
// and targets, including shadowed calls that have no unique local target.
#[derive(serde::Deserialize)]
struct Projection {
    edges: Vec<(String, String, bool)>,
    calls: Vec<(u32, Option<u32>, u32)>,
    unique: Vec<(u32, u32)>,
    types: Vec<(String, String, String)>,
}

impl DepGraph {
    pub fn fixture(facts: &CheckFactMap) -> Self {
        let saved: HashMap<PathBuf, Projection> =
            serde_json::from_str(include_str!("../../../fixtures/sql_cross_file/edges.json"))
                .unwrap();
        let mut graph = Self::default();
        for file in facts.ts.keys() {
            let root = file.ancestors().nth(3).unwrap();
            let projection = &saved[file.strip_prefix(root).unwrap()];
            for (kind, target, external) in &projection.edges {
                let edge = match kind.as_str() {
                    "import" => Edge::Import,
                    "require" => Edge::Require,
                    _ => panic!("unknown edge {kind}"),
                };
                let node = if *external {
                    NodeId::module(target)
                } else {
                    NodeId::file(file.with_file_name(target))
                };
                graph
                    .edges
                    .entry(NodeId::file(file))
                    .or_default()
                    .push((node, edge));
            }
            for (local, path, name) in &projection.types {
                graph.types.insert(
                    (file.clone(), local.clone()),
                    (file.with_file_name(path), name.clone()),
                );
            }
            for &(offset, caller, target) in &projection.calls {
                graph.calls.entry(file.clone()).or_default().push((
                    offset,
                    caller.map(CallableId),
                    CallableId(target),
                ));
            }
            for &(offset, target) in &projection.unique {
                graph
                    .unique
                    .entry(file.clone())
                    .or_default()
                    .push((offset, CallableId(target)));
            }
        }
        graph
    }
}
