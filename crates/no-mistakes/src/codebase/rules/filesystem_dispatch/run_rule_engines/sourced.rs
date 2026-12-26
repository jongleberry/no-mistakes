use super::super::{
    config_path_references, declared_payload_compatibility, dependency_license_policy,
    dynamodb_access_budgets, integration_test_no_mocks, markdown_eval_tests,
    markdown_link_display_text, no_empty_or_comments_only_files, no_mistakes_config,
    package_json_workspace_coverage, structured_config_policy, test_fixture_size_cap,
    tsconfig_file_coverage, vite_optimize_deps_nested_imports, Result, RuleFinding,
    CONFIG_PATH_REFERENCES, CONTAINER_IMAGE_POLICY, DECLARED_PAYLOAD_COMPATIBILITY,
    DEPENDENCY_LICENSE_POLICY, DYNAMODB_ACCESS_BUDGETS, GITHUB_ACTIONS_CACHE_KEY_POLICY,
    INTEGRATION_TEST_NO_MOCKS, MARKDOWN_EVAL_TESTS, MARKDOWN_LINK_DISPLAY_TEXT,
    NO_EMPTY_OR_COMMENTS_ONLY_FILES, NO_MISTAKES_CONFIG, PACKAGE_JSON_WORKSPACE_COVERAGE,
    STRUCTURED_CONFIG_POLICY, TEST_FIXTURE_SIZE_CAP, TSCONFIG_FILE_COVERAGE,
    VITE_OPTIMIZE_DEPS_NESTED_IMPORTS,
};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

#[expect(
    clippy::too_many_arguments,
    reason = "internal dispatcher threading shared prepared inputs"
)]
pub(super) fn run(
    rule_id: &str,
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: Option<&crate::codebase::check_facts::CheckFactMap>,
    defer_suppression: bool,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    snapshot: &crate::codebase::ts_source::VisiblePathSnapshot,
) -> Option<Result<Vec<RuleFinding>>> {
    if rule_id == CONTAINER_IMAGE_POLICY {
        return Some(
            super::super::container_image_policy::diagnostics_prepared(
                root,
                config,
                files,
                sources,
                session,
                defer_suppression,
            )
            .map(|output| output.findings),
        );
    }
    if rule_id == GITHUB_ACTIONS_CACHE_KEY_POLICY {
        return Some(
            super::super::github_actions_cache_key_policy::diagnostics_prepared(
                root,
                config,
                files,
                sources,
                session,
                defer_suppression,
            )
            .map(|output| output.findings),
        );
    }
    if let Some(found) = super::sourced_actions::run(
        rule_id,
        root,
        config,
        files,
        sources,
        defer_suppression,
        snapshot,
    ) {
        return Some(found);
    }
    Some(match rule_id {
        NO_MISTAKES_CONFIG => {
            no_mistakes_config::check_with_files_and_sources(root, config, files, sources)
        }
        INTEGRATION_TEST_NO_MOCKS => integration_test_no_mocks::diagnostics_prepared(
            root,
            config,
            files,
            (sources, facts),
            snapshot,
            session,
            defer_suppression,
        )
        .map(|output| output.findings),
        MARKDOWN_LINK_DISPLAY_TEXT => {
            markdown_link_display_text::check_with_files_and_sources(root, config, files, sources)
        }
        MARKDOWN_EVAL_TESTS => {
            markdown_eval_tests::check_with_files_and_sources(root, config, files, sources)
        }
        DECLARED_PAYLOAD_COMPATIBILITY => {
            declared_payload_compatibility::check_with_files_and_sources(
                root, config, files, sources,
            )
        }
        DEPENDENCY_LICENSE_POLICY => {
            dependency_license_policy::check_with_files_sources_and_deferred_suppression(
                root,
                config,
                files,
                sources,
                defer_suppression,
            )
        }
        PACKAGE_JSON_WORKSPACE_COVERAGE => {
            package_json_workspace_coverage::check_with_files_sources_and_deferred_suppression(
                root,
                config,
                files,
                sources,
                defer_suppression,
            )
        }
        STRUCTURED_CONFIG_POLICY => {
            structured_config_policy::check_with_files_and_sources(root, config, files, sources)
        }
        CONFIG_PATH_REFERENCES => {
            config_path_references::check_with_files_and_sources(root, config, files, sources)
        }
        TSCONFIG_FILE_COVERAGE => {
            tsconfig_file_coverage::check_with_files_and_sources(root, config, files, sources)
        }
        VITE_OPTIMIZE_DEPS_NESTED_IMPORTS => {
            vite_optimize_deps_nested_imports::check_with_files_sources_and_deferred_suppression(
                root,
                config,
                files,
                sources,
                defer_suppression,
            )
        }
        TEST_FIXTURE_SIZE_CAP => test_fixture_size_cap::check_with_files_and_sources(
            root,
            config,
            files,
            sources,
            defer_suppression,
            session,
        ),
        NO_EMPTY_OR_COMMENTS_ONLY_FILES => {
            no_empty_or_comments_only_files::check_with_files_and_sources(
                root, config, files, sources,
            )
        }
        DYNAMODB_ACCESS_BUDGETS => dynamodb_access_budgets::diagnostics_prepared(
            root,
            config,
            files,
            sources,
            None,
            defer_suppression,
        )
        .map(|d| d.findings),
        _ => return None,
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
