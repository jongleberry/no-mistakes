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
    let Some(tree) = tree.filter(|_| {
        path.file_name()
            .is_some_and(|n| n.as_encoded_bytes().ends_with(b"_test.go"))
    }) else {
        return reads;
    };
    let mut packages = Vec::new();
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
                    packages.push((
                        node.child_by_field_name("name")
                            .map_or("os", |n| &source[n.byte_range()]),
                        Vec::<std::ops::Range<usize>>::new(),
                    ));
                }
            }
            "short_var_declaration"
            | "var_spec"
            | "parameter_declaration"
            | "const_spec"
            | "range_clause"
            | "receive_statement"
            | "type_switch_statement"
            | "variadic_parameter_declaration" => {
                for (pkg, shadows) in &mut packages {
                    shadows.retain(|scope| node.start_byte() < scope.end);
                    if let Some(scope) = shadow(node, source, pkg) {
                        shadows.push(scope);
                    }
                }
            }
            "call_expression" => {
                let input = packages.iter().find_map(|(pkg, shadows)| {
                    if shadows
                        .iter()
                        .any(|scope| scope.contains(&node.start_byte()))
                    {
                        return None;
                    }
                    read(node, source, pkg)
                });
                if let Some((method, name)) = input {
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
        "interpreted_string_literal" => super::embed::unquote(value),
        "raw_string_literal" => Some(
            value
                .strip_prefix('`')?
                .strip_suffix('`')?
                .replace('\r', ""),
        ),
        _ => None,
    }
}

// A new binding starts after its initializer. Keep nested scopes separate:
// a function literal inside the initializer can also shadow the import.
fn shadow(node: Node<'_>, source: &str, package: &str) -> Option<std::ops::Range<usize>> {
    let (names, start, end) = match node.kind() {
        "type_switch_statement" => (
            node.child_by_field_name("alias")?,
            node.child_by_field_name("value")?.end_byte(),
            node.end_byte(),
        ),
        _ => {
            let scope =
                std::iter::successors(node.parent(), |parent| parent.parent()).find(|p| {
                    matches!(
                        p.kind(),
                        "block"
                            | "if_statement"
                            | "for_statement"
                            | "expression_switch_statement"
                            | "type_switch_statement"
                            | "type_case"
                            | "communication_case"
                            | "expression_case"
                            | "default_case"
                            | "function_declaration"
                            | "method_declaration"
                            | "func_literal"
                    )
                })?;
            (
                node.child_by_field_name("left").unwrap_or(node),
                node.end_byte(),
                scope.end_byte(),
            )
        }
    };
    let value = node
        .child_by_field_name("value")
        .map_or(node.end_byte(), |v| v.start_byte());
    let mut cursor = names.walk();
    let found = names.named_children(&mut cursor).any(|child| {
        child.end_byte() <= value
            && child.kind() == "identifier"
            && &source[child.byte_range()] == package
    });
    found.then_some(start..end)
}
