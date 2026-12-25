use self::dockerfile_directives::check_directives;
use super::dockerfile_budget::DockerfileBudget;
use super::dockerfile_walk::{DockerfileState, ScanCtx};
use super::options::CompiledOptions;
use super::policy::finding;
use super::ContainerHost;
use super::RULE_ID;
use crate::dockerfile_document::DockerfileDocument;
use no_mistakes_rule_kernel::allow_usage::AuditContext;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::source_access;
use no_mistakes_rule_kernel::suppression::SuppressionIndex;
use std::path::Path;
use tree_sitter::Node;

#[path = "dockerfile_directives.rs"]
mod dockerfile_directives;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod heredoc_tests;

pub(super) fn scan_dockerfile_with_custom_message(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &impl ContainerHost,
    opts: &CompiledOptions,
    audit: AuditContext<'_>,
) -> (AnalysisDiagnostics, bool) {
    let mut diagnostics = AnalysisDiagnostics::default();
    let content = match source_access::checked_source(sources, path, root, RULE_ID) {
        Ok(source) => source,
        Err(err_finding) => {
            diagnostics.unanalyzable(audit.unanalyzable, *err_finding);
            return (diagnostics, false);
        }
    };
    let document = sources.dockerfile_document(path, content);
    let complete = document.tree.is_some() && document.syntax_error_line.is_none();
    let index = sources.suppression_index_for_path(path);
    let index = index.as_ref().map(|index| index as &dyn SuppressionIndex);
    let walked = scan_document(rel, &document, opts, &mut diagnostics, index, audit);
    (diagnostics, complete && walked)
}

/// Scan one parsed Dockerfile, returning false when the diagnostic byte
/// budget stopped the walk before every instruction was evaluated; a
/// truncated scan must not prove exception staleness.
fn scan_document(
    rel: &str,
    document: &DockerfileDocument,
    opts: &CompiledOptions,
    diagnostics: &mut AnalysisDiagnostics,
    index: Option<&dyn SuppressionIndex>,
    audit: AuditContext<'_>,
) -> bool {
    check_directives(
        rel,
        document,
        opts,
        audit.unanalyzable,
        diagnostics,
        audit.usage,
    );
    let Some(tree) = &document.tree else {
        return true;
    };
    let normalized = document.source.as_ref();
    let root_node = tree.root_node();
    if let Some(error_line) = document.syntax_error_line {
        diagnostics.unanalyzable(
            audit.unanalyzable,
            finding(
                rel,
                error_line,
                "unanalyzable",
                "Dockerfile contains syntax errors; cannot verify all container image references."
                    .to_owned(),
            ),
        );
    }

    let mut state =
        DockerfileState::with_all_stages(collect_literal_stage_names(root_node, normalized));
    let mut budget = DockerfileBudget::new_with_custom_message(rel, index, audit.message);
    let mut cursor = root_node.walk();
    for child in root_node.named_children(&mut cursor) {
        let mut staged = AnalysisDiagnostics::default();
        state.visit_instruction(
            child,
            &mut ScanCtx {
                source: normalized,
                rel,
                opts,
                policy: audit.unanalyzable,
                diagnostics: &mut staged,
                usage: audit.usage,
            },
        );
        if !budget.append(staged, diagnostics) {
            return false;
        }
    }
    true
}

fn collect_literal_stage_names(root: Node<'_>, source: &str) -> rustc_hash::FxHashSet<String> {
    let mut names = rustc_hash::FxHashSet::default();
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

#[cfg(test)]
pub(super) mod test_support;

#[cfg(test)]
mod expansion_tests;

#[cfg(test)]
mod frontend_tests;

#[cfg(test)]
mod limits_tests;
