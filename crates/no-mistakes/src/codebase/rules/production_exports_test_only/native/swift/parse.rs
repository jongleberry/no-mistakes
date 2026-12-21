use super::super::first_tree_error_line;
use super::parse_helpers::{
    decl_name, extract_vis, is_entrypoint, is_extension, is_ident, mark_qualified_member, parse_tree,
    property_name, record_import, text, typealias_target,
};
use crate::codebase::ts_source::SourceStore;
use std::collections::{BTreeSet, HashSet};
use std::path::Path;
use tree_sitter::Node;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SwiftVis {
    Public,
    Package,
    Internal,
}

#[derive(Clone, Debug)]
pub(super) struct SwiftImport {
    pub(super) module: String,
    pub(super) testable: bool,
    pub(super) exported: bool,
}

#[derive(Clone, Debug)]
pub(super) struct SwiftDecl {
    pub(super) name: String,
    pub(super) line: usize,
    pub(super) vis: SwiftVis,
    pub(super) is_entrypoint: bool,
}

#[derive(Clone, Debug)]
pub(super) struct SwiftTypeAlias {
    pub(super) name: String,
    pub(super) line: usize,
    pub(super) target: String,
}

#[derive(Default)]
pub(super) struct ParsedSwiftFile {
    pub(super) imports: Vec<SwiftImport>,
    pub(super) decls: Vec<SwiftDecl>,
    pub(super) typealiases: Vec<SwiftTypeAlias>,
    pub(super) qualified_refs: BTreeSet<(String, String)>,
    pub(super) bare_refs: BTreeSet<String>,
    pub(super) unanalyzable: Vec<(usize, String)>,
    /// Member identifiers of qualified references: tied to their module, never bare names.
    pub(super) qualified_members: HashSet<usize>,
}

pub(super) fn parse_file(
    path: &Path,
    sources: &SourceStore,
) -> Result<ParsedSwiftFile, (usize, String)> {
    let source = sources
        .read_path(path)
        .map_err(|err| (1, format!("failed to read Swift source: {err}")))?;
    let tree = parse_tree(&source);
    let mut out = ParsedSwiftFile::default();
    if tree.root_node().has_error() {
        out.unanalyzable.push((
            first_tree_error_line(tree.root_node()),
            "Swift syntax error prevents static proof of production consumers".to_owned(),
        ));
    }
    let is_main_file = path.file_name().and_then(|n| n.to_str()) == Some("main.swift");
    let root = tree.root_node();
    let mut cursor = root.walk();
    for child in root.named_children(&mut cursor) {
        collect_top_level(child, &source, is_main_file, &mut out);
    }
    Ok(out)
}

fn collect_top_level(node: Node<'_>, src: &str, is_main_file: bool, out: &mut ParsedSwiftFile) {
    match node.kind() {
        "import_declaration" => {
            record_import(node, src, out);
            return;
        }
        "class_declaration" => {
            if is_extension(node, src) {
                collect_refs(node, src, None, out);
                return;
            }
            if let Some((name, name_id, line)) = decl_name(node, src) {
                push_decl(node, src, is_main_file, name, line, out);
                collect_refs(node, src, Some(name_id), out);
                return;
            }
        }
        "protocol_declaration" | "function_declaration" => {
            if let Some((name, name_id, line)) = decl_name(node, src) {
                push_decl(node, src, is_main_file, name, line, out);
                collect_refs(node, src, Some(name_id), out);
                return;
            }
        }
        "property_declaration" => {
            if let Some((name, name_id, line)) = property_name(node, src) {
                push_decl(node, src, is_main_file, name, line, out);
                collect_refs(node, src, Some(name_id), out);
                return;
            }
        }
        "typealias_declaration" => {
            if let Some((name, name_id, line)) = decl_name(node, src) {
                push_decl(node, src, is_main_file, name.clone(), line, out);
                if let Some(target) = typealias_target(node, src) {
                    out.typealiases.push(SwiftTypeAlias { name, line, target });
                    return;
                }
                collect_refs(node, src, Some(name_id), out);
                return;
            }
        }
        _ => {}
    }
    collect_refs(node, src, None, out);
}

fn push_decl(
    node: Node<'_>,
    src: &str,
    is_main_file: bool,
    name: String,
    line: usize,
    out: &mut ParsedSwiftFile,
) {
    if let Some(vis) = extract_vis(node, src) {
        out.decls.push(SwiftDecl {
            name,
            line,
            vis,
            is_entrypoint: is_main_file || is_entrypoint(node, src),
        });
    }
}

fn collect_refs(node: Node<'_>, src: &str, skip_id: Option<usize>, out: &mut ParsedSwiftFile) {
    if Some(node.id()) == skip_id {
        return;
    }
    match node.kind() {
        "navigation_expression" => {
            let raw = text(node, src);
            if let Some((lhs, rhs)) = raw.split_once('.') {
                let l = lhs.trim();
                let r = rhs.split(&['.', '(', '<', ' '][..]).next().unwrap_or("").trim();
                if is_ident(l) && is_ident(r) {
                    out.qualified_refs.insert((l.to_owned(), r.to_owned()));
                    mark_qualified_member(node, src, l, r, out);
                }
            }
        }
        "user_type" => {
            let raw = text(node, src);
            let parts: Vec<&str> = raw
                .split('.')
                .map(|s| s.split('<').next().unwrap_or("").trim())
                .collect();
            if parts.len() >= 2 && is_ident(parts[0]) && is_ident(parts[1]) {
                out.qualified_refs
                    .insert((parts[0].to_owned(), parts[1].to_owned()));
                mark_qualified_member(node, src, parts[0], parts[1], out);
            }
        }
        "simple_identifier" | "type_identifier" => {
            let ident = text(node, src).trim().trim_matches('`');
            if !ident.is_empty() && !out.qualified_members.contains(&node.id()) {
                if matches!(ident, "NSClassFromString" | "NSSelectorFromString") {
                    out.unanalyzable.push((
                        node.start_position().row + 1,
                        format!(
                            "dynamic runtime lookup `{ident}` prevents static proof of Swift consumers"
                        ),
                    ));
                }
                out.bare_refs.insert(ident.to_owned());
            }
        }
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_refs(child, src, skip_id, out);
    }
}
