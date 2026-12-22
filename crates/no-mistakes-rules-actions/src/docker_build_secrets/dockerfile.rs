mod commands;

use super::findings::{dockerfile_secret_message, finding, unresolved};
use super::options::CompiledOptions;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use tree_sitter::{Node, Parser, Tree};

pub fn check_dockerfile_source(
    rel: &str,
    source: &str,
    policy: Unanalyzable,
    options: &CompiledOptions,
) -> AnalysisDiagnostics {
    if options.secret_names.is_empty() {
        return AnalysisDiagnostics::default();
    }
    let normalized = source
        .strip_prefix('\u{feff}')
        .unwrap_or(source)
        .replace("\r\n", "\n");
    let source = if !normalized.is_empty() && !normalized.ends_with('\n') {
        format!("{normalized}\n")
    } else {
        normalized
    };
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_containerfile::LANGUAGE.into())
        .expect("tree-sitter-containerfile grammar");
    let tree = parser.parse(&source, None);
    check_dockerfile_tree(rel, &source, tree.as_ref(), None, policy, options)
}

pub fn check_dockerfile_tree(
    rel: &str,
    source: &str,
    tree: Option<&Tree>,
    unsupported_escape_line: Option<usize>,
    policy: Unanalyzable,
    options: &CompiledOptions,
) -> AnalysisDiagnostics {
    let mut diagnostics = AnalysisDiagnostics::default();
    if options.secret_names.is_empty() {
        return diagnostics;
    }
    if let Some(line) = unsupported_escape_line {
        diagnostics.unanalyzable(
            policy,
            unresolved(
                rel,
                line,
                "unanalyzable",
                "unsupported Dockerfile escape directive",
            ),
        );
        return diagnostics;
    }
    let Some(tree) = tree else {
        diagnostics.unanalyzable(
            policy,
            unresolved(rel, 1, "unanalyzable", "failed to parse Dockerfile"),
        );
        return diagnostics;
    };
    let recovered = tree
        .root_node()
        .has_error()
        .then(|| commands::recover(source))
        .flatten();
    let root = recovered.as_ref().unwrap_or(tree).root_node();
    let error = root
        .has_error()
        .then(|| first_error_line(root).unwrap_or(1));
    if let Some(line) = error.or_else(|| {
        root.named_children(&mut root.walk())
            .find_map(|node| commands::invalid(node, source))
    }) {
        diagnostics.unanalyzable(
            policy,
            unresolved(
                rel,
                line,
                "unanalyzable",
                "Dockerfile contains a syntax error",
            ),
        );
        return diagnostics;
    }
    let mut cursor = root.walk();
    for child in root.named_children(&mut cursor) {
        visit_node(rel, source, child, options, &mut diagnostics);
    }
    diagnostics
}

fn visit_node(
    rel: &str,
    source: &str,
    node: Node<'_>,
    options: &CompiledOptions,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let mut stack = vec![node];
    while let Some(curr) = stack.pop() {
        match curr.kind() {
            "arg_instruction" => {
                check_pairs(rel, source, curr, "arg_pair", "ARG", options, diagnostics);
            }
            "env_instruction" => {
                check_pairs(rel, source, curr, "env_pair", "ENV", options, diagnostics);
            }
            "onbuild_instruction" => {
                let mut cursor = curr.walk();
                let children: Vec<_> = curr.named_children(&mut cursor).collect();
                for inner in children.into_iter().rev() {
                    stack.push(inner);
                }
            }
            _ => {}
        }
    }
}

fn check_pairs(
    rel: &str,
    source: &str,
    node: Node<'_>,
    pair_kind: &str,
    instruction: &str,
    options: &CompiledOptions,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() != pair_kind {
            continue;
        }
        let Some(name_node) = child.child_by_field_name("name") else {
            continue;
        };
        let name = strip_quotes(source[name_node.byte_range()].trim());
        if options.matches_secret_name(name) {
            let line = name_node.start_position().row + 1;
            diagnostics.findings.push(finding(
                rel,
                line,
                name,
                dockerfile_secret_message(rel, line, instruction, name),
            ));
        }
    }
}

fn strip_quotes(text: &str) -> &str {
    text.strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .or_else(|| {
            text.strip_prefix('\'')
                .and_then(|rest| rest.strip_suffix('\''))
        })
        .unwrap_or(text)
}

fn first_error_line(node: Node<'_>) -> Option<usize> {
    if node.is_error() || node.is_missing() {
        return Some(node.start_position().row + 1);
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.has_error() {
            if let Some(line) = first_error_line(child) {
                return Some(line);
            }
        }
    }
    None
}
