use super::RuleFinding;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::SchemaCatalog;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::config_entries::ConfigEntries;
use std::path::Path;

mod offline;
#[doc(hidden)]
pub mod specs;
#[doc(hidden)]
pub use offline::{OfflineOutcome, LOCK_ORDERING_EVIDENCE_WARNING};
#[doc(hidden)]
pub use specs::{
    catalog_rule_spec, requests_replay, scans_migrations_directly, uses_migration_objects,
    CatalogCoverageRequirement, CATALOG_RULE_SPECS,
};

/// Compile each application before path filtering, then read its prepared catalog.
#[doc(hidden)]
pub fn run_catalog_rule<C>(
    root: &Path,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
    rule_id: &str,
    compile: impl Fn(&RuleDef) -> Result<(String, C)>,
    scan: impl Fn(C, &SchemaCatalog, &str) -> Vec<RuleFinding>,
) -> Result<Vec<RuleFinding>> {
    super::run_rule_applications(config, rule_id, |rule| {
        let (path, compiled) = compile(rule)?;
        let Some(catalog) = super::selected_schema_catalog(root, config, rule, facts, &path)?
        else {
            return Ok(Vec::new());
        };
        let path = (crate::codebase::postgres_analysis::hooks().catalog_report_path)(facts, &path);
        let findings = scan(compiled, catalog, path);
        locate_catalog_rule_findings(root, config, rule, catalog, path, findings)
    })
}

#[doc(hidden)]
pub fn locate_catalog_rule_findings(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    catalog: &SchemaCatalog,
    path: &str,
    mut findings: Vec<RuleFinding>,
) -> Result<Vec<RuleFinding>> {
    if catalog.from_migrations() && uses_migration_objects(&rule.rule) {
        let filter = super::path_filter::RulePathFilter::new(root, config, rule)?;
        let config_file = super::config_diagnostic::config_file(root, config, rule);
        findings.retain(|finding| {
            finding.file == path
                || finding.file == config_file
                || filter.is_match(Path::new(&finding.file))
        });
    }
    locate_shape_findings(root, config, rule, catalog, path, findings)
}

#[doc(hidden)]
pub fn locate_shape_findings(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    catalog: &SchemaCatalog,
    path: &str,
    mut findings: Vec<RuleFinding>,
) -> Result<Vec<RuleFinding>> {
    if catalog.migration_anchor().is_some() {
        let filter = super::path_filter::RulePathFilter::new(root, config, rule)?;
        let config_file = super::config_diagnostic::config_file(root, config, rule);
        // An entry is out of scope when the migration that defines its object is.
        findings.retain(|finding| {
            finding.file != config_file
                || finding
                    .target
                    .as_deref()
                    .and_then(|object| catalog.migration_object_location(object))
                    .is_none_or(|origin| filter.is_match(Path::new(&origin.file)))
        });
        let custom = rule.with_message(String::new());
        catalog.locate_shape_findings(&mut findings, &custom, path, |file| {
            filter.is_match(Path::new(file))
        });
    }
    Ok(findings)
}

#[doc(hidden)]
pub fn run_audited_catalog_rule<C>(
    context: super::PreparedRuleContext<'_>,
    rule_id: &str,
    option: &str,
    compile: impl Fn(&RuleDef, ConfigEntries) -> Result<(String, C, Vec<String>)>,
    scan: impl Fn(&SchemaCatalog, &C, &str, &super::allow_audit::AllowUsage) -> Vec<RuleFinding>,
) -> Result<Vec<RuleFinding>> {
    run_catalog_rule(
        context.root,
        context.config,
        context.facts,
        rule_id,
        |rule| {
            let entries = super::config_diagnostic::config_entries(
                context.root,
                context.config,
                context.sources,
                rule,
            );
            let (path, compiled, selectors) = compile(rule, entries)?;
            let audit = super::allow_audit::AllowAudit::new(
                context.root,
                context.config,
                rule,
                Some(context.sources),
                option,
                selectors.len(),
            );
            Ok((path, (compiled, audit, selectors)))
        },
        |(compiled, audit, selectors), catalog, path| {
            let mut findings = scan(catalog, &compiled, path, &audit.usage);
            findings.extend(audit.finish(
                |_| {
                    catalog.coverage() == crate::codebase::postgres::CatalogCoverage::Complete
                        && catalog.skipped().is_empty()
                },
                |index| selectors[index].clone(),
            ));
            findings
        },
    )
}

#[cfg(test)]
mod tests;
