use super::env::{eval_receiver, RouterState};
use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use std::collections::HashMap;
use tree_sitter::{Node, Tree};

#[derive(Clone, Debug)]
pub(super) struct GoHelperCall {
    pub(super) caller_helper: Option<String>,
    pub(super) callee_pkg: Option<String>,
    pub(super) callee_name: String,
    pub(super) line: usize,
    pub(super) arguments: Vec<RouterState>,
}

#[derive(Clone, Debug)]
pub(super) struct GoExportedHelper {
    pub(super) name: String,
    pub(super) routes: std::collections::BTreeMap<usize, Vec<NativeRouteFact>>,
    pub(super) locally_mounted: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct GoFileHttpSummary {
    pub(super) package_name: Option<String>,
    pub(super) imports: HashMap<String, String>,
    unaliased: Vec<String>,
    pub(super) helpers: Vec<GoExportedHelper>,
    pub(super) calls: Vec<GoHelperCall>,
    pub(super) gaps: Vec<usize>,
}

impl GoFileHttpSummary {
    pub(crate) fn is_empty(&self) -> bool {
        self.helpers.is_empty() && self.calls.is_empty() && self.gaps.is_empty()
    }
}

pub(super) fn populate_file_meta(tree: &Tree, source: &str, summary: &mut GoFileHttpSummary) {
    let root = tree.root_node();
    let mut cursor = root.walk();
    for child in root.named_children(&mut cursor) {
        if child.kind() == "package_clause" {
            if let Some(pkg) = child.named_child(0) {
                summary.package_name = source.get(pkg.byte_range()).map(str::to_owned);
            }
        } else if child.kind() == "import_declaration" {
            collect_imports(child, source, summary);
        }
    }
}

fn collect_imports(node: Node<'_>, source: &str, out: &mut GoFileHttpSummary) {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "import_spec_list" {
            collect_imports(child, source, out);
        } else if child.kind() == "import_spec" {
            let Some(path_node) = child.child_by_field_name("path") else {
                continue;
            };
            let raw = source
                .get(path_node.byte_range())
                .unwrap_or("")
                .trim_matches(['"', '`']);
            if raw.is_empty() {
                continue;
            }
            let alias = child
                .child_by_field_name("name")
                .and_then(|n| source.get(n.byte_range()));
            match alias {
                Some("_" | ".") => {}
                Some(local) => {
                    out.imports.insert(local.to_owned(), raw.to_owned());
                }
                None => out.unaliased.push(raw.to_owned()),
            }
        }
    }
}

pub(super) fn record_call(
    func: Node<'_>,
    args: &[RouterState],
    source: &str,
    env: &HashMap<String, RouterState>,
    line: usize,
    sink: &mut super::walk::WalkSink,
) {
    if args.is_empty() {
        return;
    }
    let (callee_pkg, callee_name) = match func.kind() {
        "identifier" => {
            let name = source.get(func.byte_range()).unwrap_or("");
            if name.is_empty() {
                return;
            }
            (None, name.to_owned())
        }
        "selector_expression" => {
            let (Some(op), Some(field)) = (
                func.child_by_field_name("operand"),
                func.child_by_field_name("field"),
            ) else {
                return;
            };
            if op.kind() != "identifier"
                || matches!(
                    eval_receiver(op, source, env),
                    RouterState::Prefix(_)
                        | RouterState::PartialGroup(_)
                        | RouterState::Parameter(..)
                        | RouterState::Inline(_)
                        | RouterState::Tainted
                )
            {
                return;
            }
            let (Some(pkg), Some(name)) = (
                source.get(op.byte_range()).filter(|s| !s.is_empty()),
                source.get(field.byte_range()).filter(|s| !s.is_empty()),
            ) else {
                return;
            };
            (Some(pkg.to_owned()), name.to_owned())
        }
        _ => return,
    };
    // Even an entirely opaque argument list can target a typed router helper
    // in another file. Only a resolved helper can turn that into a warning.
    let arguments = if args.iter().all(|a| matches!(a, RouterState::NotRouter)) {
        Vec::new()
    } else {
        args.to_vec()
    };
    sink.calls.push(GoHelperCall {
        caller_helper: sink.caller.clone(),
        callee_pkg,
        callee_name,
        line,
        arguments,
    });
}

fn should_warn_unresolved_go(
    call: &GoHelperCall,
    caller_sum: &GoFileHttpSummary,
    facts: &crate::codebase::lang_frontends::facts::LangFactMap,
) -> bool {
    if let Some(alias) = &call.callee_pkg {
        if let Some(import_path) = caller_sum.imports.get(alias) {
            if !facts.files_by_module.contains_key(import_path) {
                return false;
            }
        }
    } else if matches!(
        call.callee_name.as_str(),
        "append"
            | "len"
            | "cap"
            | "make"
            | "new"
            | "delete"
            | "panic"
            | "recover"
            | "print"
            | "println"
            | "close"
            | "copy"
            | "complex"
            | "real"
            | "imag"
            | "clear"
            | "min"
            | "max"
    ) {
        return false;
    }
    call.arguments.iter().any(|arg| {
        matches!(arg, RouterState::Tainted | RouterState::UnknownParameter)
            || arg.prefix().is_some_and(|seg| !seg.is_empty())
    })
}

include!("link_resolve.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "link_tests.rs"]
mod tests;
