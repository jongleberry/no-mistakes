use super::super::extract::TestBody;
use super::{collect_block_segments, test_span};
use std::collections::HashSet;
use tree_sitter::{Node, Parser};

pub(crate) fn parse_go_test_file(
    source: &str,
) -> Result<(tree_sitter::Tree, HashSet<String>), String> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_go::LANGUAGE.into())
        .expect("compatible Go grammar");
    let tree = parser
        .parse(source, None)
        .ok_or_else(|| "failed to parse Go file".to_string())?;
    if tree.root_node().has_error() {
        return Err("incomplete or invalid Go syntax tree".to_string());
    }
    let aliases = collect_testing_aliases(tree.root_node(), source);
    Ok((tree, aliases))
}

pub(super) fn collect(source: &str) -> Result<Vec<TestBody>, String> {
    let (tree, aliases) = parse_go_test_file(source)?;
    if aliases.is_empty() {
        return Ok(Vec::new());
    }
    let mut tests = Vec::new();
    let mut cursor = tree.root_node().walk();
    for child in tree.root_node().named_children(&mut cursor) {
        if child.kind() != "function_declaration" {
            continue;
        }
        let Some(name) = child
            .child_by_field_name("name")
            .and_then(|n| source.get(n.byte_range()))
        else {
            continue;
        };
        if !name.starts_with("Test") {
            continue;
        }
        let Some(t_param) = testing_t_param(child, source, &aliases) else {
            continue;
        };
        let Some(body) = child.child_by_field_name("body") else {
            continue;
        };
        let (segments, bounds) = collect_block_segments(body, source, |k| matches!(k, "{" | "}"));
        if !segments.is_empty() {
            tests.push(TestBody {
                collecting_classes: Vec::new(),
                line: child.start_position().row + 1,
                column: child.start_position().column + 1,
                span: test_span(child, body, bounds),
                title: Some(name.to_string()),
                suite: None,
                segments,
                expression: false,
            });
        }
        let suite = Some(child.start_byte() as u32);
        collect_subtests(body, source, &t_param, &aliases, suite, false, &mut tests);
    }
    Ok(tests)
}

fn collect_subtests(
    node: Node<'_>,
    source: &str,
    t_name: &str,
    aliases: &HashSet<String>,
    suite: Option<u32>,
    in_loop: bool,
    out: &mut Vec<TestBody>,
) {
    let next_in_loop = in_loop || node.kind() == "for_statement";
    if node.kind() == "call_expression" && !in_loop {
        if let Some(func) = node.child_by_field_name("function") {
            if func.kind() == "selector_expression" {
                let recv = func
                    .child_by_field_name("operand")
                    .and_then(|n| source.get(n.byte_range()))
                    .unwrap_or("");
                let field = func
                    .child_by_field_name("field")
                    .and_then(|n| source.get(n.byte_range()))
                    .unwrap_or("");
                if recv == t_name && field == "Run" {
                    if let Some(args) = node.child_by_field_name("arguments") {
                        let title = args
                            .named_child(0)
                            .and_then(|a| source.get(a.byte_range()))
                            .map(|s| s.trim_matches(['"', '`']).to_string());
                        if let Some(cb) = args.named_child(1).filter(|n| n.kind() == "func_literal")
                        {
                            if let Some(body) = cb.child_by_field_name("body") {
                                let (segments, bounds) =
                                    collect_block_segments(body, source, |k| {
                                        matches!(k, "{" | "}")
                                    });
                                if !segments.is_empty() {
                                    out.push(TestBody {
                                        collecting_classes: Vec::new(),
                                        line: node.start_position().row + 1,
                                        column: node.start_position().column + 1,
                                        span: test_span(node, body, bounds),
                                        title,
                                        suite,
                                        segments,
                                        expression: false,
                                    });
                                }
                                if let Some(st) = testing_t_param(cb, source, aliases) {
                                    collect_subtests(
                                        body,
                                        source,
                                        &st,
                                        aliases,
                                        Some(cb.start_byte() as u32),
                                        false,
                                        out,
                                    );
                                }
                            }
                            return;
                        }
                    }
                }
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_subtests(child, source, t_name, aliases, suite, next_in_loop, out);
    }
}

pub(crate) fn collect_testing_aliases(root: Node<'_>, source: &str) -> HashSet<String> {
    let mut aliases = HashSet::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "import_spec" {
            let path = node
                .child_by_field_name("path")
                .and_then(|p| source.get(p.byte_range()))
                .map(|s| s.trim_matches(['"', '`']));
            if path == Some("testing") {
                let alias = node
                    .child_by_field_name("name")
                    .and_then(|n| source.get(n.byte_range()))
                    .unwrap_or("testing");
                if alias != "_" {
                    aliases.insert(alias.to_string());
                }
            }
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    aliases
}

pub(crate) fn testing_t_param(
    func: Node<'_>,
    source: &str,
    aliases: &HashSet<String>,
) -> Option<String> {
    let params = func.child_by_field_name("parameters")?;
    let mut cursor = params.walk();
    for param in params
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "parameter_declaration")
    {
        let ty = param
            .child_by_field_name("type")
            .and_then(|t| source.get(t.byte_range()))?
            .trim();
        if let Some(pkg) = ty.strip_prefix('*').and_then(|s| {
            s.strip_suffix(".T")
                .or_else(|| s.strip_suffix(".B"))
                .or_else(|| s.strip_suffix(".F"))
        }) {
            if aliases.contains(pkg.trim()) {
                return param
                    .child_by_field_name("name")
                    .and_then(|n| source.get(n.byte_range()))
                    .map(str::to_string);
            }
        }
    }
    None
}

#[cfg(test)]
#[path = "go_tests.rs"]
mod tests;
