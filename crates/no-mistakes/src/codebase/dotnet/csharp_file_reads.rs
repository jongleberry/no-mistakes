mod anchors;
mod bindings;
mod delegates;
mod eval;
mod helpers;
mod syntax;

use tree_sitter::{Node, Tree};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PathPart {
    Literal(String),
    Param(usize),
    RestParams(usize),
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
                _ => return None,
            }
        }
        (!out.is_empty()).then_some(out)
    }

    pub(crate) fn substitute(&self, args: &[Option<Vec<String>>]) -> Option<Vec<String>> {
        let mut out = Vec::new();
        for part in &self.parts {
            match part {
                PathPart::Literal(value) => out.push(value.clone()),
                PathPart::Param(index) => out.extend(args.get(*index)?.as_ref()?.iter().cloned()),
                PathPart::RestParams(start) => {
                    if *start >= args.len() {
                        return None;
                    }
                    for arg in &args[*start..] {
                        out.extend(arg.as_ref()?.iter().cloned());
                    }
                }
            }
        }
        (!out.is_empty()).then_some(out)
    }

    pub(crate) fn compose(&self, args: &[Option<PathTemplate>]) -> Option<PathTemplate> {
        let mut parts = Vec::new();
        for part in &self.parts {
            match part {
                PathPart::Literal(value) => parts.push(PathPart::Literal(value.clone())),
                PathPart::Param(index) => {
                    parts.extend(args.get(*index)?.as_ref()?.parts.iter().cloned());
                }
                PathPart::RestParams(start) => {
                    if *start >= args.len() {
                        return None;
                    }
                    for arg in &args[*start..] {
                        parts.extend(arg.as_ref()?.parts.iter().cloned());
                    }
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
    pub(crate) args: Vec<Option<DelegateArg>>,
}

#[derive(Debug, Clone)]
pub(crate) struct CSharpPathHelper {
    pub(crate) owner: Option<String>,
    pub(crate) name: String,
    pub(crate) is_reader: bool,
    pub(crate) template: Option<PathTemplate>,
    pub(crate) delegate: Option<HelperDelegate>,
}

#[derive(Debug, Clone)]
pub(crate) struct CSharpPathHelperCall {
    pub(crate) receiver: Option<String>,
    pub(crate) name: String,
    pub(crate) args: Vec<Option<Vec<String>>>,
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
    for (owner, method) in &methods {
        helpers::collect_method_reads(owner.as_deref(), *method, source, &mut facts);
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
