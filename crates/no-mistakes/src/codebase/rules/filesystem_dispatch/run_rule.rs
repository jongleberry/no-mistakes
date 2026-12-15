use super as rules;
use super::{Path, PathBuf, Result, RuleFinding};

pub(super) type RuleFallback =
    fn(&Path, &crate::config::v2::NoMistakesConfig, &[PathBuf]) -> Result<Vec<RuleFinding>>;

#[derive(Clone, Copy)]
pub(super) struct RunRuleRequest<'a> {
    pub(super) rule_id: &'a str,
    pub(super) fallback: RuleFallback,
    pub(super) root: &'a Path,
    pub(super) config: &'a crate::config::v2::NoMistakesConfig,
    pub(super) files: &'a [PathBuf],
    pub(super) next_config_resolver:
        Option<&'a rules::nextjs_redirect_destinations::PreparedConfigResolver<'a>>,
    pub(super) snapshot: &'a crate::codebase::ts_source::VisiblePathSnapshot,
    pub(super) sources: &'a std::sync::Arc<crate::codebase::ts_source::SourceStore>,
    pub(super) facts: Option<&'a crate::codebase::check_facts::CheckFactMap>,
    pub(super) defer_suppression: bool,
    pub(super) session: Option<&'a crate::codebase::analysis_session::AnalysisSession>,
}

pub(super) fn run_rule_with_sources(request: RunRuleRequest<'_>) -> Result<Vec<RuleFinding>> {
    let RunRuleRequest {
        rule_id,
        fallback: _,
        root,
        config,
        files,
        snapshot,
        next_config_resolver,
        sources,
        facts,
        defer_suppression,
        session,
    } = request;
    match rule_id {
        rules::DEPENDABOT_COOLDOWN_POLICY => {
            rules::dependabot_cooldown_policy::check_prepared(root, config, files, sources, session)
        }
        rules::AGENTS_MD_MAX_SIZE => {
            rules::agents_md_max_size::check_with_files_sources_and_deferred_suppression(
                root,
                config,
                files,
                sources,
                defer_suppression,
            )
        }
        rules::AST_GREP_IGNORE_FRESHNESS => {
            rules::ast_grep_ignore_freshness::check_with_files_and_sources(
                root, config, files, sources,
            )
        }
        rules::LINT_RULE_ENFORCEMENT => {
            rules::lint_rule_enforcement::check_prepared(root, config, files, sources, facts)
        }
        rules::FORBIDDEN_LINT_SUPPRESSIONS => rules::forbidden_lint_suppressions::check_prepared(
            root,
            config,
            files,
            sources,
            facts,
            defer_suppression,
        ),
        rules::FINITE_SET_CONSISTENCY => {
            rules::finite_set_consistency::check_with_files_sources_and_facts(
                root,
                config,
                files,
                sources,
                facts.map(|facts| facts as &dyn crate::codebase::dependencies::graph::TsFactLookup),
            )
        }
        rules::FORBIDDEN_WORKSPACE_CLOSURE => {
            rules::forbidden_workspace_closure::check_with_files_and_sources(
                root, config, files, sources,
            )
        }
        rules::REQUIRED_COMPANION_IMPORTS => {
            rules::required_companion_imports::check_with_files_sources_and_facts(
                root,
                config,
                files,
                sources,
                facts.map(|facts| facts as &dyn crate::codebase::dependencies::graph::TsFactLookup),
            )
        }
        rules::DOC_CONSISTENCY => {
            rules::doc_consistency::check_with_files_and_sources(root, config, files, sources)
        }
        rules::NEXTJS_REDIRECT_DESTINATIONS => rules::nextjs_redirect_destinations::check_prepared(
            root,
            config,
            files,
            sources,
            Some(snapshot),
            next_config_resolver.expect("request boundary prepares next config resolver"),
        ),
        rules::GITHUB_ACTIONS_DOWNLOAD_INTEGRITY => {
            rules::github_actions_download_integrity::check_with_snapshot(
                root, config, files, sources, snapshot,
            )
        }
        rules::SHELLCHECK_RUNNER => {
            rules::shellcheck_runner::check_with_files_sources_and_snapshot(
                root, config, files, sources, snapshot,
            )
        }
        rules::PACKAGE_JSON_REQUIRED_FIELDS => {
            rules::package_json_required_fields::check_with_files_sources_and_deferred_suppression(
                root,
                config,
                files,
                sources,
                defer_suppression,
            )
        }
        rules::PACKAGE_JSON_NESTED_WORKSPACE_COVERAGE => {
            rules::package_json_nested_workspace_coverage::check_with_files_and_sources(
                root, config, files, sources,
            )
        }
        rules::PACKAGE_JSON_WORKSPACE_COVERAGE => {
            rules::package_json_workspace_coverage::check_with_files_and_sources(
                root, config, files, sources,
            )
        }
        rules::FILE_EXTENSION_POLICY => {
            rules::file_extension_policy::check_with_files_and_sources(root, config, files, sources)
        }
        rules::LOCKFILE_ALLOWLIST => {
            rules::lockfile_allowlist::check_with_files_and_sources(root, config, files, sources)
        }
        rules::WORKSPACE_PACKAGE_CYCLES => {
            rules::workspace_package_cycles::check_with_files_and_sources(
                root, config, files, sources,
            )
        }
        rules::PACKAGE_JSON_REGISTRY_ONLY => {
            rules::package_json_registry_only::check_with_files_sources_and_deferred_suppression(
                root,
                config,
                files,
                sources,
                defer_suppression,
            )
        }
        rules::PNPM_OVERRIDES_BAN => {
            rules::pnpm_overrides_ban::check_with_files_sources_and_deferred_suppression(
                root,
                config,
                files,
                sources,
                defer_suppression,
            )
        }
        rules::PNPM_RELEASE_AGE_POLICY => {
            rules::pnpm_release_age_policy::check_with_files_sources_and_deferred_suppression(
                root,
                config,
                files,
                sources,
                defer_suppression,
            )
        }
        rules::PRODUCTION_DEPENDENCY_DECLARATIONS => {
            rules::production_dependency_declarations::check_with_files_sources_and_facts(
                root,
                config,
                files,
                sources,
                facts.map(|facts| facts as &dyn crate::codebase::dependencies::graph::TsFactLookup),
            )
        }
        rules::NO_GIT_IDENTITY_MUTATION => {
            rules::no_git_identity_mutation::check_with_files_and_sources(
                root, config, files, sources,
            )
        }
        rules::NO_SPARSE_CHECKOUT => {
            rules::no_sparse_checkout::check_with_files_sources_and_deferred_suppression(
                root,
                config,
                files,
                sources,
                defer_suppression,
            )
        }
        rules::NO_TEST_GIT_SHA => {
            rules::no_test_git_sha::check_with_files_and_sources(root, config, files, sources)
        }
        rules::TEST_EMAIL_DOMAIN_POLICY => {
            rules::test_email_domain_policy::check_with_files_and_sources(
                root, config, files, sources,
            )
        }
        _ => super::run_rule_engines::run(request),
    }
}
