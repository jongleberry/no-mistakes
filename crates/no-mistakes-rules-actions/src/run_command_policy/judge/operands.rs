use super::{unanalyzable, words, Hit};
use crate::docker_build_secrets::secret_expr::mask_github_expressions;
use tree_sitter::{Node, Parser};

/// The word scanner treats shell separators as command boundaries. Hide only
/// parser-proven expression ranges, retaining line numbers and executable bodies.
pub(super) fn parse(
    script: &str,
    offset: usize,
    literal: bool,
    hits: &mut Vec<Hit>,
) -> words::Parse {
    if !literal {
        if let Some(parsed) = words::try_parse_bourne_variadics(script) {
            return parsed;
        }
    }
    // GitHub expands expressions before Bash runs. Only the grammar sees the
    // byte-aligned mask, so dynamic command names retain their original text.
    let Some(masked) = mask_github_expressions(script) else {
        return words::parse_variadics_step(script, literal);
    };
    let Some(tree) = bash_tree(&masked) else {
        hits.push(unanalyzable(
            offset + 1,
            String::new(),
            "could not parse the Bash script to check command policies.".into(),
        ));
        return words::parse_with_quoted_variadics("");
    };
    let mut pending = vec![tree.root_node()];
    let mut projected = String::new();
    let mut from = 0;
    let mut bodies = Vec::new();
    while let Some(node) = pending.pop() {
        // In source order, descendants inside the last projected range are
        // operands. The loop body starts at its end and is ordinary shell again.
        let operand = node.start_byte() < from;
        if node.kind() == "command_substitution"
            || (operand && node.kind() == "process_substitution")
        {
            // The recursive policy scan owns deeper substitutions and its depth limit.
            if operand && !node.has_error() {
                let start = node.child(0).unwrap().end_byte();
                let stop = node.child(node.child_count() - 1).unwrap().start_byte();
                bodies.push((
                    node.start_position().row + 1,
                    start,
                    script[start..stop].to_owned(),
                ));
            }
            continue;
        }
        descend(node, &mut pending);
        if operand {
            continue;
        }
        let Some(end) = expression_end(node) else {
            continue;
        };
        if node.has_error() {
            hits.push(unanalyzable(
                offset + node.start_position().row + 1,
                String::new(),
                "contains an unrecognized Bash expression. Check the arithmetic or conditional syntax.".into(),
            ));
        }
        projected.push_str(&script[from..node.start_byte()]);
        projected.push(' ');
        projected.extend(script[node.start_byte()..end].matches('\n'));
        from = end;
    }
    projected.push_str(&script[from..]);
    let mut parsed = words::parse_variadics_step(&projected, literal);
    parsed.substitutions.extend(bodies);
    parsed
}

fn expression_end(node: Node<'_>) -> Option<usize> {
    match node.kind() {
        "compound_statement" if node.child(0)?.kind() == "((" => Some(node.end_byte()),
        "test_command" if node.child(0)?.kind() == "[[" => Some(node.end_byte()),
        "c_style_for_statement" => Some(node.child_by_field_name("body")?.start_byte()),
        "ERROR" if matches!(node.child(0)?.kind(), "((" | "[[") => Some(node.end_byte()),
        _ => None,
    }
}

pub(super) fn descend<'a>(node: Node<'a>, stack: &mut Vec<Node<'a>>) {
    let start = stack.len();
    stack.extend(node.named_children(&mut node.walk()));
    stack[start..].reverse();
}

pub(super) fn bash_tree(script: &str) -> Option<tree_sitter::Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .ok()?;
    parser.parse(script, None)
}
