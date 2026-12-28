use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(super) fn is_rust_path(path: &Path) -> bool {
    path.extension().and_then(|extension| extension.to_str()) == Some("rs")
}

pub(super) struct CandidateClass {
    pub(super) includes_metadata: bool,
    pub(super) tracked_only: bool,
    pub(super) includes_repository_inventory: bool,
    pub(super) inventory_only: bool,
}

pub(super) fn classify(rule_id: &str, repository_scoped: bool) -> CandidateClass {
    use super::{
        AST_GREP_IGNORE_FRESHNESS, BANNED_PATHS, CONFIG_PATH_REFERENCES,
        FORBIDDEN_WORKSPACE_CLOSURE, MARKDOWN_MERMAID_VALIDATION, MARKDOWN_REACHABILITY,
        MARKDOWN_STRUCTURE_BUDGET, NO_MISTAKES_CONFIG, PACKAGE_JSON_NESTED_WORKSPACE_COVERAGE,
        PRODUCTION_DEPENDENCY_DECLARATIONS, TSCONFIG_FILE_COVERAGE, VERSION_PIN_CONSISTENCY,
    };
    let markdown = matches!(
        rule_id,
        MARKDOWN_MERMAID_VALIDATION | MARKDOWN_REACHABILITY | MARKDOWN_STRUCTURE_BUDGET
    );
    CandidateClass {
        includes_metadata: rule_id == FORBIDDEN_WORKSPACE_CLOSURE
            || rule_id == PRODUCTION_DEPENDENCY_DECLARATIONS,
        tracked_only: rule_id == BANNED_PATHS
            || rule_id == TSCONFIG_FILE_COVERAGE
            || rule_id == VERSION_PIN_CONSISTENCY
            || matches!(
                rule_id,
                CONFIG_PATH_REFERENCES
                    | AST_GREP_IGNORE_FRESHNESS
                    | NO_MISTAKES_CONFIG
                    | PACKAGE_JSON_NESTED_WORKSPACE_COVERAGE
            ),
        includes_repository_inventory: (rule_id == BANNED_PATHS && repository_scoped)
            || markdown
            || matches!(
                rule_id,
                CONFIG_PATH_REFERENCES
                    | AST_GREP_IGNORE_FRESHNESS
                    | NO_MISTAKES_CONFIG
                    | TSCONFIG_FILE_COVERAGE
            ),
        inventory_only: markdown,
    }
}

fn is_mermaid_document(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            ["md", "markdown", "mdx"]
                .iter()
                .any(|candidate| extension.eq_ignore_ascii_case(candidate))
        })
}

pub(super) fn markdown_inventory_path_allowed(
    request_root: &Path,
    path: &Path,
    roots: &[PathBuf],
    skip: &HashSet<&str>,
) -> bool {
    // Baselines are JSON companions rather than documentation targets, so
    // retain them for the rule's tracked-baseline validation.
    if !is_mermaid_document(path) {
        return true;
    }
    !crate::codebase::ts_source::is_under_skipped_dir(request_root, path, skip)
        && roots.iter().any(|root| {
            path.starts_with(root)
                && !crate::codebase::ts_source::is_under_skipped_dir(root, path, skip)
        })
}
