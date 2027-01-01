use super::env::{RouterCallRef, RouterState};
use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use std::collections::HashMap;
use tree_sitter::{Node, Tree};

#[derive(Clone, Debug)]
pub(super) struct GoLocalGap {
    pub(super) line: usize,
    pub(super) message: String,
    pub(super) routes: Vec<NativeRouteFact>,
}

#[derive(Clone, Debug)]
pub(super) struct GoHelperCall {
    pub(super) caller_helper: Option<(Option<String>, String)>,
    pub(super) callee_pkg: Option<String>,
    pub(super) receiver_type: Option<String>,
    pub(super) callee_name: String,
    pub(super) line: usize,
    pub(super) arguments: Vec<RouterState>,
    pub(super) mount_prefix: Option<RouterState>,
    pub(super) is_callback: bool,
}

#[derive(Clone, Debug)]
pub(super) struct GoExportedHelper {
    pub(super) receiver_type: Option<String>,
    pub(super) name: String,
    pub(super) routes: std::collections::BTreeMap<usize, Vec<NativeRouteFact>>,
    pub(super) locally_mounted: bool,
    pub(super) unknown_return: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct GoFileHttpSummary {
    pub(super) package_name: Option<String>,
    pub(super) imports: HashMap<String, String>,
    pub(super) unaliased: Vec<String>,
    pub(super) helpers: Vec<GoExportedHelper>,
    pub(super) calls: Vec<GoHelperCall>,
    pub(super) gaps: Vec<usize>,
    pub(super) local_gaps: Vec<GoLocalGap>,
}

impl GoFileHttpSummary {
    pub(crate) fn is_empty(&self) -> bool {
        self.helpers.is_empty()
            && self.calls.is_empty()
            && self.gaps.is_empty()
            && self.local_gaps.is_empty()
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
            match child
                .child_by_field_name("name")
                .and_then(|n| source.get(n.byte_range()))
            {
                Some("_" | ".") => {}
                Some(local) => {
                    out.imports.insert(local.to_owned(), raw.to_owned());
                }
                None => out.unaliased.push(raw.to_owned()),
            }
        }
    }
}

pub(super) fn record_mount_call(
    call_ref: &RouterCallRef,
    mount_prefix: RouterState,
    sink: &mut super::walk::WalkSink,
) -> usize {
    let idx = sink.calls.len();
    sink.calls.push(GoHelperCall {
        caller_helper: sink.caller.clone(),
        callee_pkg: call_ref.pkg.clone(),
        receiver_type: call_ref.receiver_type.clone(),
        callee_name: call_ref.name.clone(),
        line: call_ref.line,
        arguments: Vec::new(),
        mount_prefix: Some(mount_prefix),
        is_callback: false,
    });
    idx
}
