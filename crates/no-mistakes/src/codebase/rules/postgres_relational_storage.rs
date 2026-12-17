use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::relational_storage::{
    compile, evaluate, Compiled, ObjectEntry, Options, TypeEntry, RULE_ID,
};

super::prepared_rule_entrypoints!(super::check_prepared_schema_rule, compile_applications);

fn compile_applications(config: &NoMistakesConfig) -> Result<()> {
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        compile(&options, rule.message.clone())?;
    }
    Ok(())
}

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    _files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_rule_applications(config, RULE_ID, |rule| {
        let options: Options = rule.try_rule_options()?;
        let audits = [
            ("aliases", &options.aliases),
            ("opaqueIds", &options.opaque_ids),
            ("opaqueJson", &options.opaque_json),
        ]
        .into_iter()
        .map(|(option, entries)| {
            let selectors = entries
                .iter()
                .map(|entry| entry.object.trim().to_string())
                .collect::<Vec<_>>();
            let audit = super::allow_audit::AllowAudit::new(
                root,
                config,
                rule,
                Some(sources),
                option,
                selectors.len(),
            );
            (audit, selectors)
        })
        .collect::<Vec<_>>();
        let compiled = compile(&options, rule.message.clone())?;
        let Some(catalog) = super::selected_schema_catalog(
            root,
            config,
            rule,
            facts,
            &options.schema_catalog_path,
        )?
        else {
            return Ok(Vec::new());
        };
        let path = facts.catalog_report_path(&options.schema_catalog_path);
        let evaluation = evaluate(&compiled, catalog, path);
        let proven = super::catalog_rule::migration_object_scope_unfiltered(rule, catalog)
            && catalog.skipped().is_empty()
            && (catalog.can_audit_relation_allowances()
                || catalog.can_audit_column_allowances()
                || catalog.can_audit_shape_inventory_allowances());
        let evidence = [
            (
                evaluation.used_aliases,
                evaluation.inconclusive_aliases,
            ),
            (
                evaluation.used_opaque_ids,
                evaluation.inconclusive_opaque_ids,
            ),
            (
                evaluation.used_opaque_json,
                evaluation.inconclusive_opaque_json,
            ),
        ];
        let mut evaluated = evaluation.findings;
        for ((audit, selectors), (used, inconclusive)) in audits.into_iter().zip(evidence) {
            audit.usage.record(used.into_iter().zip(inconclusive));
            evaluated.extend(audit.finish(|_| proven, |index| selectors[index].clone()));
        }
        super::catalog_rule::locate_shape_findings(
            root,
            config,
            rule,
            catalog,
            path,
            evaluated,
        )
    })
}
