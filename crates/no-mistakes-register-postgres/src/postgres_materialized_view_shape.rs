use crate::CheckFactMapPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::materialized_view_shape::{
    compile, evaluate, usable, BaseTable, Compiled, Options, RULE_ID,
};

super::prepared_rule_entrypoints!(super::check_prepared_schema_rule, compile_applications);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_rule_applications(config, RULE_ID, |rule| {
        let opts: Options = rule.try_rule_options()?;
        let mut compiled = compile(&opts)?;
        compiled.report_unknown_indexes = matches!(
            config.effective_rule_analysis(rule)?.unanalyzable,
            no_mistakes_core::config::v2::Unanalyzable::Report
                | no_mistakes_core::config::v2::Unanalyzable::Error
        );
        let Some(catalog) =
            super::selected_schema_catalog(root, config, rule, facts, &compiled.path)?
        else {
            return Ok(Vec::new());
        };
        let path = facts.catalog_report_path(&opts.schema_catalog_path);
        compiled.path = path.to_owned();
        let views = super::allow_audit::AllowAudit::new(
            root,
            config,
            rule,
            Some(sources),
            "allow",
            opts.allow.len(),
        );
        let tables = super::allow_audit::AllowAudit::new(
            root,
            config,
            rule,
            Some(sources),
            "allowBaseTables",
            opts.allow_base_tables.len(),
        );
        let (findings, complete) =
            no_mistakes_postgres_rules::materialized_view_shape::evaluate_audited(
                &compiled,
                catalog,
                rule.message.as_deref(),
                Some((&views.usage, &tables.usage)),
            );
        let mut findings = super::catalog_rule::locate_catalog_rule_findings(
            root, config, rule, catalog, path, findings,
        )?;
        // A live projection has no repository file to select.
        let whole_catalog_selected = if catalog.from_migrations()
            || facts.catalog_projection_path(&opts.schema_catalog_path) == Some(None)
        {
            rule.include.is_empty() && rule.exclude.is_empty() && rule.projects.is_empty()
        } else {
            let catalog_path = no_mistakes_core::config::resolve(root, Path::new(path));
            files.contains(&catalog_path)
        };
        let complete = complete
            && whole_catalog_selected
            && catalog.can_audit_shape_allowances()
            && catalog.skipped().is_empty();
        findings.extend(views.finish(|_| complete, |index| opts.allow[index].object.clone()));
        findings.extend(tables.finish(
            |_| complete,
            |index| opts.allow_base_tables[index].table.clone(),
        ));
        Ok(findings)
    })
}

fn compile_applications(config: &NoMistakesConfig) -> Result<Vec<Compiled>> {
    config
        .rule_applications(RULE_ID)
        .into_iter()
        .map(|rule| compile(&rule.try_rule_options()?))
        .collect()
}

#[cfg(test)]
mod tests;
