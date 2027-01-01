use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes_core::codebase::dependencies::EdgeKind;
use no_mistakes_core::fx::{fx_map, FxHashMap, FxHashSet};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Finds the import in an origin that leads to a forbidden target. The finding stays on
/// line 1, where existing suppressions are, so the message names the line to change.
pub(super) struct FirstImport<'a> {
    graph: &'a DepGraph,
    facts: Option<&'a CheckFactMap>,
    allowed: Option<&'a HashSet<EdgeKind>>,
    reaching: FxHashMap<NodeId, FxHashSet<PathBuf>>,
    beyond: Beyond,
}

/// What each imported file of one origin reaches without passing through that origin.
#[derive(Default)]
struct Beyond {
    origin: HashSet<PathBuf>,
    reached: FxHashMap<PathBuf, FxHashSet<NodeId>>,
}

impl<'a> FirstImport<'a> {
    pub(super) fn new(
        graph: &'a DepGraph,
        facts: Option<&'a CheckFactMap>,
        allowed: Option<&'a HashSet<EdgeKind>>,
    ) -> Self {
        Self {
            graph,
            facts,
            allowed,
            reaching: fx_map(),
            beyond: Beyond::default(),
        }
    }

    /// `, from the import on line N`, or nothing when no import statement leads there,
    /// for example because the path starts with a route or a queue.
    pub(super) fn describe(&mut self, origin: &Path, target: &NodeId) -> String {
        let specifier = match target {
            NodeId::Module(specifier) => Some(specifier.as_ref()),
            _ => None,
        };
        self.phrase(origin, target, specifier)
    }

    /// The same for a target that is not in the graph: `importer` names it directly.
    pub(super) fn describe_specifier(
        &mut self,
        origin: &Path,
        importer: &Path,
        specifier: &str,
    ) -> String {
        let specifier = (origin == importer).then_some(specifier);
        self.phrase(origin, &NodeId::file(importer), specifier)
    }

    fn phrase(&mut self, origin: &Path, target: &NodeId, specifier: Option<&str>) -> String {
        self.line(origin, target, specifier)
            .map_or_else(String::new, |line| {
                format!(", from the import on line {line}")
            })
    }

    fn line(&mut self, origin: &Path, target: &NodeId, specifier: Option<&str>) -> Option<u32> {
        let imports = &self.facts?.ts.get(origin)?.ts.imports;
        let (graph, allowed) = (self.graph, self.allowed);
        let reaching = self.reaching.entry(target.clone()).or_insert_with(|| {
            graph
                .dependents_of(std::slice::from_ref(target), None, allowed)
                .iter()
                .map(|entry| &entry.node)
                .chain([target])
                .filter_map(|node| node.as_file().map(Path::to_path_buf))
                .collect()
        });
        // An import that names the target needs no file; any other leads through one.
        // The exact name comes first: `node:fs/promises` is not the import of `node:fs`.
        let mut candidates = imports
            .iter()
            .filter(|import| graph.follows_import(origin, &import.specifier, import.kind, allowed))
            .filter_map(|import| {
                if specifier.is_some_and(|name| names_module(&import.specifier, name)) {
                    let subpath = specifier != Some(import.specifier.as_str());
                    return Some((subpath, import.line, None));
                }
                let file =
                    graph.resolved_import_file_for_kind(origin, &import.specifier, import.kind)?;
                (file != origin && reaching.contains(file)).then_some((
                    true,
                    import.line,
                    Some(file),
                ))
            })
            .collect::<Vec<_>>();
        candidates.sort_unstable();
        candidates
            .into_iter()
            .find(|(_, _, file)| file.is_none_or(|file| self.leads_beyond(origin, file, target)))
            .map(|(_, line, _)| line)
    }

    /// In an import cycle, a file can reach the target only by coming back through the origin.
    /// Its import is then not the one to change.
    fn leads_beyond(&mut self, origin: &Path, file: &Path, target: &NodeId) -> bool {
        if !self.beyond.origin.contains(origin) {
            self.beyond = Beyond {
                origin: HashSet::from([origin.to_path_buf()]),
                reached: fx_map(),
            };
        }
        let Beyond { origin, reached } = &mut self.beyond;
        let reached = reached.entry(file.to_path_buf()).or_insert_with(|| {
            let start = NodeId::file(file);
            self.graph
                .deps_of_excluding_files(std::slice::from_ref(&start), self.allowed, origin)
                .iter()
                .map(|entry| owner(&entry.node))
                .chain([start.clone()])
                .collect()
        });
        reached.contains(&owner(target))
    }
}

/// A symbol counts as the file that declares it.
fn owner(node: &NodeId) -> NodeId {
    node.as_file().map_or_else(|| node.clone(), NodeId::file)
}

/// `lodash/fp` is an import of the module `lodash`.
fn names_module(specifier: &str, module: &str) -> bool {
    specifier
        .strip_prefix(module)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}
