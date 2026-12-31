use super::{NodeId, Path, ResolvedCallSite, relative_slash_path};
use no_mistakes_rule_kernel::finding::FindingCause;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// Causes named in the message; `causes` carries up to `STRUCTURED_CAUSES`.
const MESSAGE_CAUSES: usize = 5;
const STRUCTURED_CAUSES: usize = 25;

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Cause {
    Dispatch {
        file: PathBuf,
        line: u32,
        offset: u32,
        callee: String,
        detail: String,
    },
    Limit {
        name: &'static str,
        value: usize,
        node: NodeId,
    },
    Generator(NodeId),
}

fn display_node(root: &Path, node: &NodeId) -> String {
    no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(&node.display_name(root)))
}

#[derive(Default)]
pub(super) struct Outcome {
    pub(super) assertion: bool,
    pub(super) missing_members: BTreeSet<NodeId>,
    pub(super) unresolved_members: bool,
    pub(super) uncertain_from_memo: bool,
    pub(super) causes: BTreeSet<Cause>,
    pub(super) source_failures: BTreeMap<PathBuf, String>,
}

impl Outcome {
    pub(super) fn merge_node(&mut self, other: Outcome) {
        self.assertion |= other.assertion;
        self.unresolved_members |= other.unresolved_members;
        self.uncertain_from_memo |= other.uncertain_from_memo;
        self.causes.extend(other.causes);
        self.source_failures.extend(other.source_failures);
    }

    pub(super) fn uncertain(&self) -> bool {
        self.missing_members.is_empty()
            && (self.unresolved_members || (!self.assertion && !self.causes.is_empty()))
    }

    pub(super) fn dispatch(&mut self, site: &ResolvedCallSite, detail: impl Into<String>) {
        self.causes.insert(Cause::Dispatch {
            file: site.file.to_path_buf(),
            line: site.line,
            offset: site.offset,
            callee: site.source_callee.to_string(),
            detail: detail.into(),
        });
    }

    pub(super) fn limit(&mut self, name: &'static str, value: usize, node: &NodeId) {
        self.causes.insert(Cause::Limit {
            name,
            value,
            node: node.clone(),
        });
    }

    pub(super) fn reason(&self, root: &Path) -> String {
        let shown = self.causes.iter().take(MESSAGE_CAUSES);
        let mut causes = shown
            .map(|cause| match cause {
                Cause::Dispatch {
                    file,
                    line,
                    callee,
                    detail,
                    ..
                } => format!(
                    "unresolved dispatch at {}:{line} callee `{callee}` ({detail})",
                    relative_slash_path(root, file)
                ),
                Cause::Limit { name, value, node } => format!(
                    "traversal limit {name}={value}; last module {}",
                    display_node(root, node)
                ),
                Cause::Generator(node) => format!(
                    "generator body execution is not modeled in {}",
                    display_node(root, node)
                ),
            })
            .collect::<Vec<_>>()
            .join("; ");
        if self.causes.len() > MESSAGE_CAUSES {
            causes.push_str(&format!("; +{} more", self.causes.len() - MESSAGE_CAUSES));
        }
        format!("unanalyzable coverage producer: {causes}; model the dispatch ownership, rewrite it statically, or adjust the named traversal limit")
    }

    pub(super) fn finding_causes(&self, root: &Path) -> Vec<FindingCause> {
        let rel = |file: &Path| relative_slash_path(root, file);
        self.causes
            .iter()
            .take(STRUCTURED_CAUSES)
            .map(|cause| match cause {
                Cause::Dispatch {
                    file,
                    line,
                    callee,
                    detail,
                    ..
                } => FindingCause {
                    kind: "unresolved-dispatch",
                    file: rel(file),
                    line: Some(*line as usize),
                    callee: Some(callee.clone()),
                    detail: detail.clone(),
                },
                Cause::Limit { name, value, node } => FindingCause {
                    kind: "traversal-limit",
                    file: rel(node.as_file().expect("callable file")),
                    line: None,
                    callee: None,
                    detail: format!(
                        "{name}={value}; last module {}",
                        display_node(root, node)
                    ),
                },
                Cause::Generator(node) => FindingCause {
                    kind: "unmodeled-generator",
                    file: rel(node.as_file().expect("callable file")),
                    line: None,
                    callee: None,
                    detail: display_node(root, node),
                },
            })
            .collect()
    }
}
