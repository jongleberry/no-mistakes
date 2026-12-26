use super::rules::nextjs_redirect_destinations;
use super::{
    run_prepared_filesystem_rules, Path, PathBuf, PreparedFilesystemRuleInputs, Result, RuleFinding,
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
    if super::rules::postgres_sql_statement_policy::needs_manifest_imports(config)
        && prepared
            .next_config_resolver
            .is_some_and(|resolver| resolver.imports().is_none())
    {
        return Err(anyhow::anyhow!(
            "postgres-sql-statement-policy planEvidence.scenarioManifests requires a manifest-capable prepared resolver; omit next_config_resolver so filesystem dispatch prepares one"
        ));
    }
    if prepared.next_config_resolver.is_none()
        && (nextjs_redirect_destinations::needs_project_imports(config)
            || super::rules::postgres_sql_statement_policy::needs_manifest_imports(config))
    {
        let sources = std::sync::Arc::clone(&prepared.sources);
        return nextjs_redirect_destinations::with_visible_snapshot(
            root,
            config,
            files,
            prepared.snapshot,
            &sources,
            |resolver| {
                run_prepared_filesystem_rules(
                    root,
                    config,
                    files,
                    PreparedFilesystemRuleInputs {
                        dependency_graph: None,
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
