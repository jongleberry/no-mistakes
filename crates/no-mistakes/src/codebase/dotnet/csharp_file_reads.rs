mod anchors;
mod bindings;
mod delegates;
mod eval;
mod helpers;
mod parameters;
mod sinks;
mod syntax;

pub(crate) use delegates::resolve_delegate;

use tree_sitter::{Node, Tree};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PathPart {
    Literal(String),
    Param(usize),
    Optional(PathTemplate),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct PathTemplate {
    pub(crate) parts: Vec<PathPart>,
}

impl PathTemplate {
    pub(crate) fn from_literals(values: Vec<String>) -> Self {
        Self {
            parts: values.into_iter().map(PathPart::Literal).collect(),
        }
    }

    pub(crate) fn as_literals(&self) -> Option<Vec<String>> {
        let mut out = Vec::with_capacity(self.parts.len());
        for part in &self.parts {
            match part {
                PathPart::Literal(value) => out.push(value.clone()),
                PathPart::Optional(group) => out.extend(group.as_literals()?),
                PathPart::Param(_) => return None,
            }
        }
        (!out.is_empty()).then_some(out)
    }

    /// Expand at the sink, after helper arguments and suffixes are known.
    pub(crate) fn literal_paths(&self) -> Vec<Vec<String>> {
        // Bound independent loop combinations. Keep the unchanged prefix
        // first and the fully appended path last even at the limit.
        const MAX_PATHS: usize = 64;
        let mut paths = vec![Vec::new()];
        for part in &self.parts {
            match part {
                PathPart::Literal(value) => {
                    for path in &mut paths {
                        path.push(value.clone());
                    }
                }
                PathPart::Param(_) => return Vec::new(),
                PathPart::Optional(group) => {
                    let mut alternatives = paths.clone();
                    for suffix in group.literal_paths() {
                        for prefix in &paths {
                            if alternatives.len() == MAX_PATHS {
                                alternatives.pop();
                            }
                            let mut joined = prefix.clone();
                            joined.extend_from_slice(&suffix);
                            alternatives.push(joined);
                        }
                    }
                    paths = alternatives;
                }
            }
        }
        paths.retain(|path| !path.is_empty());
        paths
    }

    pub(crate) fn compose(&self, args: &[Option<PathTemplate>]) -> Option<PathTemplate> {
        let mut parts = Vec::new();
        for part in &self.parts {
            match part {
                PathPart::Literal(value) => parts.push(PathPart::Literal(value.clone())),
                PathPart::Optional(group) => {
                    if let Some(bound) = group.compose(args) {
                        parts.push(PathPart::Optional(bound));
                    }
                }
                PathPart::Param(index) => {
                    parts.extend(args.get(*index)?.as_ref()?.parts.iter().cloned());
                }
            }
        }
        (!parts.is_empty()).then_some(PathTemplate { parts })
    }
}

#[derive(Debug, Clone)]
pub(crate) enum DelegateArg {
    Template(PathTemplate),
    Call(Box<HelperDelegate>),
}

#[derive(Debug, Clone)]
pub(crate) struct HelperDelegate {
    pub(crate) receiver: Option<String>,
    pub(crate) name: String,
    args: Vec<(Option<String>, Option<DelegateArg>)>,
}

#[derive(Debug, Clone)]
pub(crate) struct CSharpPathHelper {
    params: Vec<parameters::Parameter>,
    pub(crate) owner: Option<String>,
    pub(crate) name: String,
    pub(crate) is_reader: bool,
    pub(crate) template: Option<PathTemplate>,
    pub(crate) delegate: Option<HelperDelegate>,
}

#[derive(Debug, Clone)]
pub(crate) struct CSharpPathHelperCall {
    pub(crate) call: HelperDelegate,
    pub(crate) inside_sink: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct CSharpFileReadFacts {
    pub(crate) direct_paths: Vec<Vec<String>>,
    pub(crate) helpers: Vec<CSharpPathHelper>,
    pub(crate) helper_calls: Vec<CSharpPathHelperCall>,
}

pub(super) fn extract_csharp_file_reads(tree: &Tree, source: &str) -> CSharpFileReadFacts {
    if !may_have_file_reads(source) {
        return CSharpFileReadFacts::default();
    }
    let mut facts = CSharpFileReadFacts::default();
    let mut methods = Vec::new();
    collect_methods(tree.root_node(), source, None, &mut methods);
    let mut raw_helpers = Vec::new();
    for (owner, method) in &methods {
        if let Some(helper) = helpers::summarize_method(owner.as_deref(), *method, source) {
            raw_helpers.push(helper);
        }
    }
    delegates::resolve_local_delegates(&mut raw_helpers);
    facts.helpers = raw_helpers;
    for (_, method) in &methods {
        helpers::collect_method_reads(*method, source, &mut facts);
    }
    facts.direct_paths.sort();
    facts.direct_paths.dedup();
    facts
}

fn may_have_file_reads(source: &str) -> bool {
    // Any file with a call may define a quote-free path/read helper or invoke one.
    source.contains('(')
}

fn collect_methods<'a>(
    node: Node<'a>,
    source: &str,
    owner: Option<&str>,
    out: &mut Vec<(Option<String>, Node<'a>)>,
) {
    let next_owner = match node.kind() {
        "class_declaration" | "struct_declaration" | "record_declaration" => node
            .child_by_field_name("name")
            .map(|n| clean_ident(n, source)),
        _ => None,
    };
    let effective = next_owner.as_deref().or(owner);
    if node.kind() == "method_declaration" {
        out.push((effective.map(str::to_owned), node));
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_methods(child, source, effective, out);
    }
}

fn clean_ident(node: Node<'_>, source: &str) -> String {
    source[node.byte_range()]
        .trim_start_matches('@')
        .to_string()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "csharp_file_reads_tests.rs"]
mod tests;
