use super::{Dependency, PackageNode, RULE_ID};
use globset::GlobSet;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::RuleSources;
use no_mistakes_rule_kernel::validate_options::ConfigPath;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

pub(super) struct Traversal<'a> {
    root: &'a Path,
    nodes: &'a BTreeMap<String, PackageNode>,
    workspace_names: &'a BTreeSet<String>,
    forbidden: &'a GlobSet,
    source_filter: &'a no_mistakes_core::codebase::rules::path_filter::RulePathFilter,
    sources: Option<&'a SourceStore>,
}

impl<'a> Traversal<'a> {
    pub(super) fn new(
        root: &'a Path,
        nodes: &'a BTreeMap<String, PackageNode>,
        workspace_names: &'a BTreeSet<String>,
        forbidden: &'a GlobSet,
        source_filter: &'a no_mistakes_core::codebase::rules::path_filter::RulePathFilter,
        sources: Option<&'a SourceStore>,
    ) -> Self {
        Self {
            root,
            nodes,
            workspace_names,
            forbidden,
            source_filter,
            sources,
        }
    }

    /// The dependency's own line. A name read from a lockfile alone has none.
    fn key_line(&self, node: &PackageNode, dep: &Dependency) -> usize {
        let key = ConfigPath::default().key(&dep.field).key(&dep.name);
        self.sources
            .and_then(|sources| sources.key_line(&node.manifest, &key))
            .unwrap_or(1)
    }

    pub(super) fn collect_findings_for_package<'b>(
        &'b self,
        start: &'b str,
        findings: &mut Vec<RuleFinding>,
    ) {
        let Some(start_node) = self.nodes.get(start) else {
            return;
        };
        if !self.source_filter.is_match(&start_node.manifest) {
            return;
        }
        let mut sink = FindingSink {
            ecosystem: if start_node.manifest.ends_with("Cargo.toml") {
                "Cargo"
            } else {
                "package.json"
            },
            root: self.root,
            start,
            findings,
        };
        // Claim nodes when enqueued so the first breadth-first route remains the
        // winning route while merged/duplicate routes never carry their own path.
        let mut predecessors: BTreeMap<&'b str, Option<&'b str>> = BTreeMap::from([(start, None)]);
        let mut queue = VecDeque::from([start]);
        while let Some(package) = queue.pop_front() {
            let Some(node) = self.nodes.get(package) else {
                continue;
            };
            for dep in &node.deps {
                if let Some(target) = matched_forbidden_name(dep, self.forbidden) {
                    if target != start
                        || (sink.ecosystem == "Cargo"
                            && dep.workspace_name.as_deref() != Some(start))
                    {
                        let mut chain = reconstruct_chain(start, package, &predecessors);
                        if let Some(observer) = self.sources.and_then(SourceStore::observer) {
                            observer
                                .increment("forbidden_workspace_closure.path_reconstructions", 1);
                        }
                        chain.push(if dep.field == "Cargo.lock" {
                            dep.resolved_name.as_deref().unwrap_or(target)
                        } else {
                            target
                        });
                        sink.push(&chain, target, (node, self.key_line(node, dep)));
                    }
                }
                let Some(workspace_dep) = dep.workspace_name.as_deref() else {
                    continue;
                };
                if self.workspace_names.contains(workspace_dep)
                    && !predecessors.contains_key(workspace_dep)
                {
                    predecessors.insert(workspace_dep, Some(package));
                    queue.push_back(workspace_dep);
                }
            }
        }
    }
}

fn reconstruct_chain<'a>(
    start: &'a str,
    package: &'a str,
    predecessors: &BTreeMap<&'a str, Option<&'a str>>,
) -> Vec<&'a str> {
    let mut chain = vec![package];
    let mut current = package;
    while current != start {
        let previous = predecessors
            .get(current)
            .copied()
            .flatten()
            .expect("every queued workspace package has a predecessor");
        chain.push(previous);
        current = previous;
    }
    chain.reverse();
    chain
}

fn matched_forbidden_name<'a>(dep: &'a Dependency, forbidden: &GlobSet) -> Option<&'a str> {
    if forbidden.is_match(&dep.name) {
        return Some(dep.name.as_str());
    }
    dep.resolved_name
        .as_ref()
        .filter(|name| forbidden.is_match(name.as_str()))
        .map(String::as_str)
}

struct FindingSink<'a> {
    ecosystem: &'static str,
    root: &'a Path,
    start: &'a str,
    findings: &'a mut Vec<RuleFinding>,
}

impl FindingSink<'_> {
    fn push(&mut self, chain: &[&str], target: &str, (node, line): (&PackageNode, usize)) {
        let file = relative_slash_path(self.root, &node.manifest);
        let chain_text = chain.join(" -> ");
        self.findings.push(RuleFinding { causes: Vec::new(),
            rule: RULE_ID.to_string(),
            file,
            line,
            message: format!(
                "{} reaches forbidden package '{}' through {} dependency chain: {chain_text}. Remove the dependency or move it outside this workspace closure.",
                self.start, target, self.ecosystem
            ),
            import: Some(chain_text),
            target: Some(target.to_string()), uncovered_lines: Vec::new()
        });
    }
}
