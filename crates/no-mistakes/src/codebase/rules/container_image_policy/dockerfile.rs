use super::dockerfile_walk::{DockerfileState, ScanCtx};
use super::options::CompiledOptions;
use super::policy::finding;
use super::RULE_ID;
use crate::codebase::rules::source_access;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::borrow::Cow;
use std::path::Path;
use tree_sitter::{Node, Parser};

pub(super) fn scan_dockerfile(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    opts: &CompiledOptions,
    policy: Unanalyzable,
) -> AnalysisDiagnostics {
    let mut diagnostics = AnalysisDiagnostics::default();
    let content = match source_access::checked_source(sources, path, root, RULE_ID) {
        Ok(source) => source,
        Err(err_finding) => {
            diagnostics.unanalyzable(policy, *err_finding);
            return diagnostics;
        }
    };
    scan_dockerfile_source(rel, &content, opts, policy, &mut diagnostics);
    diagnostics
}

pub(super) fn scan_dockerfile_source(
    rel: &str,
    content: &str,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    diagnostics: &mut AnalysisDiagnostics,
) {
    if let Some(line) = unsupported_escape_line(content) {
        diagnostics.unanalyzable(
            policy,
            finding(
                rel,
                line,
                "unanalyzable",
                "Dockerfile uses an unsupported escape directive; use the default backslash escape to verify image references.".to_owned(),
            ),
        );
        return;
    }
    let mut parser = Parser::new();
    parser
        .set_language(&no_mistakes_tree_sitter_dockerfile::LANGUAGE.into())
        .expect("vendored tree-sitter-dockerfile grammar");
    let normalized: Cow<'_, str> = if content.contains("\r\n") {
        let mut owned = content.replace("\r\n", "\n");
        if !owned.ends_with('\n') {
            owned.push('\n');
        }
        Cow::Owned(owned)
    } else if content.is_empty() || content.ends_with('\n') {
        Cow::Borrowed(content)
    } else {
        Cow::Owned(format!("{content}\n"))
    };
    let Some(tree) = parser.parse(normalized.as_ref(), None) else {
        return;
    };
    let root_node = tree.root_node();
    if root_node.has_error() {
        let error_line = first_error_line(root_node).unwrap_or(1);
        diagnostics.unanalyzable(
            policy,
            finding(
                rel,
                error_line,
                "unanalyzable",
                "Dockerfile contains syntax errors; cannot verify all container image references."
                    .to_owned(),
            ),
        );
    }

    let mut ctx = ScanCtx {
        source: normalized.as_ref(),
        rel,
        opts,
        policy,
        diagnostics,
    };
    let all_stages = collect_literal_stage_names(root_node, normalized.as_ref());
    let mut state = DockerfileState::with_all_stages(all_stages);
    let mut cursor = root_node.walk();
    for child in root_node.named_children(&mut cursor) {
        state.visit_instruction(child, &mut ctx);
    }
}

fn unsupported_escape_line(source: &str) -> Option<usize> {
    for (index, line) in source.trim_start_matches('\u{feff}').lines().enumerate() {
        let Some((key, value)) = line.trim_start().strip_prefix('#').and_then(|body| body.split_once('=')) else {
            break;
        };
        let key = key.trim();
        if key.eq_ignore_ascii_case("escape") {
            return (value.trim() != "\\").then_some(index + 1);
        }
        if !key.eq_ignore_ascii_case("syntax") && !key.eq_ignore_ascii_case("check") {
            break;
        }
    }
    None
}

fn collect_literal_stage_names(root: Node<'_>, source: &str) -> crate::fx::FxHashSet<String> {
    let mut names = crate::fx::FxHashSet::default();
    let mut cursor = root.walk();
    for child in root.named_children(&mut cursor) {
        if child.kind() != "from_instruction" {
            continue;
        }
        if let Some(alias) = child.child_by_field_name("as") {
            let text = source[alias.byte_range()].trim();
            if !text.is_empty() && !text.contains('$') {
                names.insert(text.to_ascii_lowercase());
            }
        }
    }
    names
}

fn first_error_line(node: Node<'_>) -> Option<usize> {
    if node.is_error() || node.is_missing() {
        return Some(node.start_position().row + 1);
    }
    let mut cursor = node.walk();
    let found = node
        .children(&mut cursor)
        .filter(|child| child.has_error())
        .find_map(first_error_line);
    found
}
