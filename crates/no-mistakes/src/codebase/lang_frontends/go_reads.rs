//! The Go test process starts in its package directory. Production callers
//! can run elsewhere, so only resolve package-relative literals in tests.
use crate::codebase::ts_resolver::normalize_path;
use std::path::{Path, PathBuf};
use tree_sitter::{Node, Tree};

#[derive(Default)]
pub(super) struct Reads {
    pub files: Vec<PathBuf>,
    pub dirs: Vec<PathBuf>,
}

pub(super) fn extract(path: &Path, tree: Option<&Tree>, source: &str) -> Reads {
    let mut reads = Reads::default();
    let Some(tree) = tree.filter(|_| path.to_string_lossy().ends_with("_test.go")) else {
        return reads;
    };
    let mut package = None;
    let mut cursor = tree.walk();
    loop {
        let node = cursor.node();
        match node.kind() {
            "import_spec" => {
                if node
                    .child_by_field_name("path")
                    .and_then(|n| literal(n, source))
                    .as_deref()
                    == Some("os")
                {
                    package = Some(
                        node.child_by_field_name("name")
                            .map_or("os", |n| &source[n.byte_range()]),
                    );
                }
            }
            "call_expression" => {
                if let Some((method, name)) = package.and_then(|pkg| read(node, source, pkg)) {
                    let target = normalize_path(&path.with_file_name(name));
                    if method == "ReadDir" {
                        reads.dirs.push(target);
                    } else {
                        reads.files.push(target);
                    }
                }
            }
            _ => {}
        }
        if !cursor.goto_first_child() {
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    return reads;
                }
            }
        }
    }
}

fn read<'a>(node: Node<'_>, source: &'a str, package: &str) -> Option<(&'a str, String)> {
    let function = node.child_by_field_name("function")?;
    let receiver = function.child_by_field_name("operand")?;
    if &source[receiver.byte_range()] != package {
        return None;
    }
    let method = &source[function.child_by_field_name("field")?.byte_range()];
    if !matches!(method, "ReadFile" | "Open" | "ReadDir") {
        return None;
    }
    let args = node.child_by_field_name("arguments")?;
    let mut cursor = args.walk();
    let argument = args.named_children(&mut cursor).find(|n| !n.is_extra())?;
    let name = literal(argument, source)?;
    Path::new(&name).is_relative().then_some((method, name))
}

fn literal(node: Node<'_>, source: &str) -> Option<String> {
    let value = &source[node.byte_range()];
    match node.kind() {
        "interpreted_string_literal" => serde_json::from_str(value).ok(),
        "raw_string_literal" => Some(
            value
                .strip_prefix('`')?
                .strip_suffix('`')?
                .replace('\r', ""),
        ),
        _ => None,
    }
}
