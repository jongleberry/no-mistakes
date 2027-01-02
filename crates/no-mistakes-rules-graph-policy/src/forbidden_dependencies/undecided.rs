//! A forbidden file that only an undecided Rust name would lead to. That is not
//! a fact about the repository, so it follows `options.unanalyzable`.
use super::helpers::edge_kind_str;
use super::selectors::Selectors;
use super::RULE_ID;
use globset::GlobSet;
use no_mistakes_core::codebase::dependencies::graph::{
    DepGraph, ImportRoles, NameGap, NodeEntry, NodeId,
};
use no_mistakes_core::codebase::dependencies::{EdgeKind, ModuleGlobMatcher};
use no_mistakes_core::fx::{FxHashMap, PathSet};
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::HashSet;
use std::path::Path;
use std::rc::Rc;

pub(super) type Gaps<'a> = FxHashMap<&'a Path, Vec<&'a NameGap>>;

/// The undecided links of the graph by their source, if the rule follows them.
pub(super) fn gaps_by_source<'a>(
    graph: &'a DepGraph,
    allowed: Option<&HashSet<EdgeKind>>,
) -> Gaps<'a> {
    let mut gaps = Gaps::default();
    if allowed.is_none_or(|set| set.contains(&EdgeKind::RustUse)) {
        for gap in graph.name_gaps() {
            gaps.entry(gap.source.as_path()).or_default().push(gap);
        }
    }
    gaps
}

/// What one root must not reach.
pub(super) struct Forbidden<'a> {
    pub root: &'a Path,
    pub origin: &'a Path,
    pub module_matcher: Option<&'a ModuleGlobMatcher>,
    pub file_matcher: Option<&'a GlobSet>,
    pub selectors: &'a Selectors<'a>,
}

impl Forbidden<'_> {
    fn matches_file(&self, path: &Path) -> bool {
        let rel = path.strip_prefix(self.root).unwrap_or(path);
        self.file_matcher
            .is_some_and(|m| m.is_match(RepoPath::slash_portable_display(rel)))
    }

    /// The edges that make `node` forbidden, when it is.
    pub(super) fn matched_via(&self, node: &NodeId, via: &[EdgeKind]) -> Option<Vec<EdgeKind>> {
        match node {
            NodeId::Module(spec) => self
                .module_matcher
                .and_then(|m| m.matched_via(spec.as_ref(), via)),
            NodeId::File(path) | NodeId::Symbol { file: path, .. } => (self.matches_file(path)
                && !self.selectors.allows(self.origin, path))
            .then(|| via.to_vec()),
            NodeId::QueueJob { .. }
            | NodeId::WorkflowJob { .. }
            | NodeId::WorkflowStep { .. }
            | NodeId::TrpcProcedure { .. } => None,
        }
    }
}

pub(super) struct Walk<'a, F> {
    pub gaps: &'a Gaps<'a>,
    /// Everything `deps_of` returns for one file.
    pub deps: F,
    pub root_str: &'a str,
    pub file: &'a str,
}

/// One finding for each forbidden node that the root reaches only if an
/// undecided name is real. The flag says that such a link leads to a forbidden
/// file, so an allow entry for it cannot be judged as unused.
pub(super) fn findings<F: Fn(&Path) -> Rc<[NodeEntry]>>(
    walk: &Walk<'_, F>,
    forbidden: &Forbidden<'_>,
    entries: &[NodeEntry],
) -> (Vec<RuleFinding>, bool) {
    if walk.gaps.is_empty() {
        return (Vec::new(), false);
    }
    let mut seen = PathSet::default();
    seen.insert(forbidden.origin.to_path_buf());
    let mut known = HashSet::new();
    for entry in entries {
        known.insert(&entry.node);
        seen.extend(entry.node.as_file().map(Path::to_path_buf));
    }
    let mut queue: Vec<&Path> = seen.iter().map(|path| path.as_path()).collect();
    queue.sort_unstable();
    let mut queue: Vec<&NameGap> = queue
        .iter()
        .flat_map(|path| walk.gaps.get(path).into_iter().flatten().copied())
        .collect();
    let mut reported = HashSet::new();
    let mut leads_to_forbidden = false;
    let mut findings = Vec::new();
    let mut next = 0;
    while let Some(gap) = queue.get(next).copied() {
        next += 1;
        if !seen.insert(gap.target.clone()) {
            continue;
        }
        queue.extend(
            walk.gaps
                .get(gap.target.as_path())
                .into_iter()
                .flatten()
                .copied(),
        );
        let target = NodeEntry {
            node: NodeId::file(gap.target.clone()),
            depth: 1,
            via: vec![EdgeKind::RustUse],
            roles: ImportRoles::EMPTY,
            uncertain: false,
        };
        let behind = (walk.deps)(&gap.target);
        for entry in std::iter::once(&target).chain(behind.iter()) {
            if let Some(path) = entry.node.as_file() {
                leads_to_forbidden |= forbidden.matches_file(path);
                if path != gap.target && seen.insert(path.to_path_buf()) {
                    queue.extend(walk.gaps.get(path).into_iter().flatten().copied());
                }
            }
            if known.contains(&entry.node) {
                continue;
            }
            let Some(via) = forbidden.matched_via(&entry.node, &entry.via) else {
                continue;
            };
            let name = RepoPath::slash_portable_display(Path::new(
                &entry.node.display_name(forbidden.root),
            ));
            if reported.insert(name.clone()) {
                findings.push(finding(walk, forbidden.root, gap, &name, &via));
            }
        }
    }
    (findings, leads_to_forbidden)
}

fn finding<F>(
    walk: &Walk<'_, F>,
    root: &Path,
    gap: &NameGap,
    name: &str,
    via: &[EdgeKind],
) -> RuleFinding {
    let source = gap.source.strip_prefix(root).unwrap_or(&gap.source);
    let via: Vec<String> = via.iter().map(edge_kind_str).collect();
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: walk.file.to_string(),
        line: 1,
        message: format!(
            "cannot verify whether {} reaches forbidden '{name}': `{}` in {} may be the one \
             that {} declares, and nothing it is written on says which. Write or import the \
             type so the link can be read, or set options.unanalyzable to advise or ignore.",
            walk.root_str,
            gap.name,
            RepoPath::slash_portable_display(source),
            RepoPath::slash_portable_display(gap.target.strip_prefix(root).unwrap_or(&gap.target)),
        ),
        import: Some(via.join(",")),
        target: Some("unanalyzable".to_string()),
    }
}
