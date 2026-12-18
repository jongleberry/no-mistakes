use super::rules::{nextjs_redirect_destinations, NEXTJS_REDIRECT_DESTINATIONS};
use super::{
    rule_enabled, run_prepared_filesystem_rules, Path, PathBuf, PreparedFilesystemRuleInputs,
    Result, RuleFinding,
};

pub(super) fn run(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    files: &[PathBuf],
    prepared: PreparedFilesystemRuleInputs<'_>,
    facts: Option<&crate::codebase::check_facts::CheckFactMap>,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let session = prepared.session;
    if prepared.next_config_resolver.is_none()
        && (rule_enabled(config, NEXTJS_REDIRECT_DESTINATIONS)
            || super::rules::postgres_sql_statement_policy::needs_manifest_imports(config))
    {
        let sources = std::sync::Arc::clone(&prepared.sources);
        return nextjs_redirect_destinations::with_standalone_resolver(
            root,
            config,
            files,
            &sources,
            |resolver| {
                run_prepared_filesystem_rules(
                    root,
                    config,
                    files,
                    PreparedFilesystemRuleInputs {
                        next_config_resolver: Some(resolver),
                        ..prepared
                    },
                    facts,
                    defer_suppression,
                    session,
                )
            },
        );
    }
    run_prepared_filesystem_rules(
        root,
        config,
        files,
        prepared,
        facts,
        defer_suppression,
        session,
    )
}
