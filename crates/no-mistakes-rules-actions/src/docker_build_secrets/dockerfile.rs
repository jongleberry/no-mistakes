use super::findings::{dockerfile_secret_message, finding, unresolved};
use super::options::CompiledOptions;
use crate::dockerfile_document::DockerfileDocument;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use std::sync::Arc;
use tree_sitter::Node;

pub fn check_dockerfile_source(
    rel: &str,
    source: &str,
    policy: Unanalyzable,
    options: &CompiledOptions,
) -> AnalysisDiagnostics {
    if options.secret_names.is_empty() {
        return AnalysisDiagnostics::default();
    }
    let document = DockerfileDocument::parse(Arc::from(source));
    check_dockerfile_document(rel, &document, policy, options)
}

pub fn check_dockerfile_document(
    rel: &str,
    document: &DockerfileDocument,
    policy: Unanalyzable,
    options: &CompiledOptions,
) -> AnalysisDiagnostics {
    let mut diagnostics = AnalysisDiagnostics::default();
    if options.secret_names.is_empty() {
        return diagnostics;
    }
    if let Some(line) = document.unsupported_escape_line {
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
    let Some(tree) = &document.tree else {
        diagnostics.unanalyzable(
            policy,
            unresolved(rel, 1, "unanalyzable", "failed to parse Dockerfile"),
        );
        return diagnostics;
    };
    if let Some(line) = document.syntax_error_line {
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
    let root = tree.root_node();
    let source = document.source.as_ref();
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
                let start = stack.len();
                let mut cursor = curr.walk();
                stack.extend(curr.named_children(&mut cursor));
                stack[start..].reverse();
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
