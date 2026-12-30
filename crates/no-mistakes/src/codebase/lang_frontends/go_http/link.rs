use super::env::{eval_receiver, GoHelper, RouterState};
use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use std::collections::HashMap;
use tree_sitter::{Node, Tree};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum GoCallPrefix {
    Known(String),
    Unreadable,
}

#[derive(Clone, Debug)]
pub(super) struct GoHelperCall {
    pub(super) caller_helper: Option<String>,
    pub(super) callee_pkg: Option<String>,
    pub(super) callee_name: String,
    pub(super) line: usize,
    pub(super) prefix: GoCallPrefix,
    pub(super) receiver_is_router: bool,
}

#[derive(Clone, Debug)]
pub(super) struct GoExportedHelper {
    pub(super) name: String,
    pub(super) routes: Vec<NativeRouteFact>,
    pub(super) locally_mounted: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct GoFileHttpSummary {
    pub(super) package_name: Option<String>,
    pub(super) imports: HashMap<String, String>,
    pub(super) helpers: Vec<GoExportedHelper>,
    pub(super) calls: Vec<GoHelperCall>,
}

impl GoFileHttpSummary {
    pub(crate) fn is_empty(&self) -> bool {
        self.helpers.is_empty() && self.calls.is_empty()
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
            collect_imports(child, source, &mut summary.imports);
        }
    }
}

fn collect_imports(node: Node<'_>, source: &str, out: &mut HashMap<String, String>) {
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
                .and_then(|n| source.get(n.byte_range()))
                .filter(|a| *a != "_" && *a != ".");
            let local = alias
                .or_else(|| raw.rsplit('/').next())
                .unwrap_or(raw)
                .to_owned();
            out.insert(local, raw.to_owned());
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Records potential cross-file Go router helper calls"
)]
pub(super) fn record_call(
    func: Node<'_>,
    args: &[Node<'_>],
    source: &str,
    helpers: &HashMap<String, GoHelper<'_>>,
    env: &HashMap<String, RouterState>,
    line: usize,
    caller_helper: Option<&str>,
    sink: &mut Vec<GoHelperCall>,
) {
    let (callee_pkg, callee_name, is_local, receiver_is_router) = match func.kind() {
        "identifier" => {
            let name = source.get(func.byte_range()).unwrap_or("");
            if name.is_empty() {
                return;
            }
            (None, name.to_owned(), helpers.contains_key(name), false)
        }
        "selector_expression" => {
            let (Some(op), Some(field)) = (
                func.child_by_field_name("operand"),
                func.child_by_field_name("field"),
            ) else {
                return;
            };
            if op.kind() != "identifier" {
                return;
            }
            let pkg = source.get(op.byte_range()).unwrap_or("");
            let name = source.get(field.byte_range()).unwrap_or("");
            if pkg.is_empty() || name.is_empty() {
                return;
            }
            let is_router = matches!(
                eval_receiver(op, source, env),
                RouterState::Prefix(_)
                    | RouterState::PartialGroup(_)
                    | RouterState::Inline(_)
                    | RouterState::Tainted
            );
            (Some(pkg.to_owned()), name.to_owned(), false, is_router)
        }
        _ => return,
    };
    for arg in args {
        let prefix = match eval_receiver(*arg, source, env) {
            RouterState::Prefix(p) | RouterState::PartialGroup(p) if !is_local => {
                GoCallPrefix::Known(p)
            }
            RouterState::Tainted => GoCallPrefix::Unreadable,
            _ => continue,
        };
        sink.push(GoHelperCall {
            caller_helper: caller_helper.map(str::to_owned),
            callee_pkg,
            callee_name,
            line,
            prefix,
            receiver_is_router,
        });
        break;
    }
}

fn should_warn_unresolved_go(
    call: &GoHelperCall,
    prefix: &GoCallPrefix,
    caller_sum: &GoFileHttpSummary,
    facts: &crate::codebase::lang_frontends::facts::LangFactMap,
) -> bool {
    if call.receiver_is_router {
        return false;
    }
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
    matches!(prefix, GoCallPrefix::Unreadable)
        || matches!(prefix, GoCallPrefix::Known(seg) if !seg.is_empty())
}

include!("link_resolve.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "link_tests.rs"]
mod tests;
