use super::dockerfile_walk::{DockerfileState, ScanCtx};
use self::dockerfile_directives::check_directives;
use super::options::CompiledOptions;
use super::policy::{diagnostic_bytes, finding};
use super::RULE_ID;
use crate::codebase::rules::source_access;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::borrow::Cow;
use std::path::Path;
use tree_sitter::{Node, Parser};

#[path = "dockerfile_directives.rs"]
mod dockerfile_directives;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "dockerfile_tests.rs"]
mod dockerfile_tests;

const MAX_DIAGNOSTIC_BYTES: usize = 1024 * 1024;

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
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    if !check_directives(rel, content, opts, policy, diagnostics) {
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

    let mut state = DockerfileState::with_all_stages(collect_literal_stage_names(root_node, &normalized));
    let mut retained_bytes = diagnostic_bytes(&diagnostics.findings)
        .saturating_add(diagnostic_bytes(&diagnostics.advisories));
    let mut cursor = root_node.walk();
    for child in root_node.named_children(&mut cursor) {
        let mut staged = AnalysisDiagnostics::default();
        state.visit_instruction(child, &mut ScanCtx {
            source: &normalized,
            rel,
            opts,
            policy,
            diagnostics: &mut staged,
        });
        retained_bytes = retained_bytes
            .saturating_add(diagnostic_bytes(&staged.findings))
            .saturating_add(diagnostic_bytes(&staged.advisories));
        if retained_bytes > MAX_DIAGNOSTIC_BYTES {
            let limit_policy = if staged.has_failures() { Unanalyzable::Report } else { policy };
            diagnostics.unanalyzable(limit_policy, finding(
                rel,
                child.start_position().row + 1,
                "unanalyzable",
                "Dockerfile image diagnostics exceeded their byte budget; simplify repeated image references.".to_owned(),
            ));
            break;
        }
        diagnostics.append(staged);
    }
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

fn first_error_line(root: Node<'_>) -> Option<usize> {
    let mut cursor = root.walk();
    loop {
        let node = cursor.node();
        if node.is_error() || node.is_missing() {
            return Some(node.start_position().row + 1);
        }
        if node.has_error() && cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return None;
            }
        }
    }
}
