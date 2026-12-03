use super::dockerfile_budget::DockerfileBudget;
use super::dockerfile_walk::{DockerfileState, ScanCtx};
use self::dockerfile_directives::check_directives;
use super::options::CompiledOptions;
use super::policy::finding;
use super::RULE_ID;
use crate::codebase::dockerfile_document::DockerfileDocument;
use crate::codebase::rules::source_access;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::suppression::SuppressionIndex;
use std::path::Path;
use tree_sitter::Node;

#[path = "dockerfile_directives.rs"]
mod dockerfile_directives;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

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
    let document = sources.dockerfile_document(path, content);
    let index = sources.suppressions_for_path(path);
    let index = index.as_ref().map(|index| index as &dyn SuppressionIndex);
    scan_document(rel, &document, opts, policy, &mut diagnostics, index);
    diagnostics
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub(super) fn scan_dockerfile_source(
    rel: &str,
    content: &str,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let document = DockerfileDocument::parse(content.into());
    scan_document(rel, &document, opts, policy, diagnostics, None);
}

fn scan_document(
    rel: &str,
    document: &DockerfileDocument,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    diagnostics: &mut AnalysisDiagnostics,
    index: Option<&dyn SuppressionIndex>,
) {
    check_directives(rel, document, opts, policy, diagnostics);
    let Some(tree) = &document.tree else {
        return;
    };
    let normalized = document.source.as_ref();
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

    let mut state = DockerfileState::with_all_stages(collect_literal_stage_names(root_node, normalized));
    let mut budget = DockerfileBudget::new(rel, index);
    let mut cursor = root_node.walk();
    for child in root_node.named_children(&mut cursor) {
        let mut staged = AnalysisDiagnostics::default();
        state.visit_instruction(child, &mut ScanCtx {
            source: normalized,
            rel,
            opts,
            policy,
            diagnostics: &mut staged,
        });
        if !budget.append(staged, diagnostics) {
            break;
        }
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
