use crate::CheckFactMapPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::required_comments::{
    compile_options, evaluate, Compiled, Evaluation, ObjectKind, Options, RULE_ID,
};

super::prepared_rule_entrypoints!(super::check_prepared_schema_rule, compile_applications);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    _files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_catalog_rule(
        root,
        config,
        facts,
        RULE_ID,
        |rule| {
            let options: Options = rule.try_rule_options()?;
            let compiled = compile_options(&options)?.with_config_entries(
                super::config_diagnostic::config_entries(root, config, sources, rule),
            );
            let selectors = options.exempt_column_name_patterns;
            let audit = super::allow_audit::AllowAudit::new(
                root,
                config,
                rule,
                Some(sources),
                "exemptColumnNamePatterns",
                selectors.len(),
            );
            Ok((
                compiled.schema_catalog_path.clone(),
                (compiled, audit, selectors),
            ))
        },
        |(mut compiled, audit, selectors), catalog, path| {
            compiled.schema_catalog_path = path.to_owned();
            let evaluation = evaluate(&compiled, catalog);
            facts.report_deferred_type(RULE_ID, catalog, evaluation.deferred);
            audit
                .usage
                .suppress(evaluation.used_exempt_column_name_patterns.into_iter());
            let mut findings = evaluation.findings;
            findings.extend(audit.finish(
                |_| compiled.can_audit_exemptions(catalog),
                |index| selectors[index].clone(),
            ));
            findings
        },
    )
}

fn compile_applications(config: &NoMistakesConfig) -> Result<Vec<Compiled>> {
    config
        .rule_applications(RULE_ID)
        .into_iter()
        .map(|rule| compile_options(&rule.try_rule_options()?))
        .collect()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod pattern_tests;
