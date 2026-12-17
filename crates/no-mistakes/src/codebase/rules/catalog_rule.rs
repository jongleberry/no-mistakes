use super::RuleFinding;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::SchemaCatalog;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use std::path::Path;

mod offline;
pub(crate) mod specs;
pub(crate) use offline::{OfflineOutcome, LOCK_ORDERING_EVIDENCE_WARNING};
pub(crate) use specs::{
    catalog_rule_spec, scans_migrations_directly, uses_migration_objects,
    CatalogCoverageRequirement,
};

/// Compile each application before path filtering, then read its prepared catalog.
pub(crate) fn run_catalog_rule<C>(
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
        let path = facts.catalog_report_path(&path);
        let findings = scan(compiled, catalog, path);
        locate_catalog_rule_findings(root, config, rule, catalog, path, findings)
    })
}

pub(super) fn locate_catalog_rule_findings(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    catalog: &SchemaCatalog,
    path: &str,
    mut findings: Vec<RuleFinding>,
) -> Result<Vec<RuleFinding>> {
    if catalog.from_migrations() && uses_migration_objects(&rule.rule) {
        let filter = super::path_filter::RulePathFilter::new(root, config, rule)?;
        findings
            .retain(|finding| finding.file == path || filter.is_match(Path::new(&finding.file)));
    }
    locate_shape_findings(root, config, rule, catalog, path, findings)
}

pub(super) fn locate_shape_findings(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    catalog: &SchemaCatalog,
    path: &str,
    mut findings: Vec<RuleFinding>,
) -> Result<Vec<RuleFinding>> {
    if catalog.migration_anchor().is_some() {
        let filter = super::path_filter::RulePathFilter::new(root, config, rule)?;
        catalog.locate_shape_findings(&mut findings, path, |file| filter.is_match(Path::new(file)));
    }
    Ok(findings)
}

pub(crate) fn run_audited_catalog_rule<C>(
    context: super::PreparedRuleContext<'_>,
    rule_id: &str,
    option: &str,
    compile: impl Fn(&RuleDef) -> Result<(String, C, Vec<String>, bool)>,
    scan: impl Fn(&SchemaCatalog, &C, &str, &super::allow_audit::AllowUsage, bool) -> Vec<RuleFinding>,
) -> Result<Vec<RuleFinding>> {
    run_catalog_rule(
        context.root,
        context.config,
        context.facts,
        rule_id,
        |rule| {
            let (path, compiled, selectors, unfiltered) = compile(rule)?;
            let audit = super::allow_audit::AllowAudit::new(
                context.root,
                context.config,
                rule,
                Some(context.sources),
                option,
                selectors.len(),
            );
            Ok((path, (compiled, audit, selectors, unfiltered)))
        },
        |(compiled, audit, selectors, unfiltered), catalog, path| {
            let mut findings = scan(catalog, &compiled, path, &audit.usage, unfiltered);
            findings.extend(audit.finish(
                |_| shape_allowance_proven_scope(catalog, unfiltered),
                |index| selectors[index].clone(),
            ));
            findings
        },
    )
}

pub(crate) fn shape_allowance_proven(
    rule: &crate::config::v2::schema::RuleDef,
    catalog: &SchemaCatalog,
) -> bool {
    migration_object_scope_unfiltered(rule, catalog)
        && catalog.can_audit_shape_allowances()
        && catalog.skipped().is_empty()
}

pub(crate) fn shape_allowance_proven_scope(catalog: &SchemaCatalog, unfiltered: bool) -> bool {
    (!catalog.from_migrations() || unfiltered)
        && catalog.can_audit_shape_allowances()
        && catalog.skipped().is_empty()
}

pub(crate) fn migration_object_scope_unfiltered(
    rule: &crate::config::v2::schema::RuleDef,
    catalog: &SchemaCatalog,
) -> bool {
    !catalog.from_migrations()
        || !uses_migration_objects(&rule.rule)
        || (rule.include.is_empty() && rule.exclude.is_empty() && rule.projects.is_empty())
}

pub(crate) fn finish_catalog_allowance(
    audit: &super::allow_audit::AllowAudit,
    usage: &super::allow_audit::AllowUsage,
    proven: bool,
    selectors: &[String],
) -> Vec<RuleFinding> {
    usage.copy_marks_into(&audit.usage);
    audit.finish(|_| proven, |index| selectors[index].clone())
}

/// Shared body of catalog shape rules whose audit tracks one `allow` list: compile
/// each application, evaluate the selected catalog, and finish the allowance audit.
pub(crate) fn run_shape_allowance_rule<O, C>(
    context: super::PreparedRuleContext<'_>,
    rule_id: &str,
    compile: impl Fn(&O, Option<String>) -> Result<C>,
    evaluate: impl Fn(&C, &SchemaCatalog, &str) -> Vec<RuleFinding>,
    usage: impl Fn(&C) -> &super::allow_audit::AllowUsage,
    selectors: impl Fn(&O) -> Vec<String>,
    catalog_path: impl Fn(&O) -> &str,
) -> Result<Vec<RuleFinding>>
where
    O: for<'de> serde::Deserialize<'de> + Default,
{
    let super::PreparedRuleContext {
        root,
        config,
        sources,
        facts,
        ..
    } = context;
    super::run_rule_applications(config, rule_id, |rule| {
        let options: O = rule.try_rule_options()?;
        let selectors = selectors(&options);
        let audit = super::allow_audit::AllowAudit::new(
            root,
            config,
            rule,
            Some(sources),
            "allow",
            selectors.len(),
        );
        let compiled = compile(&options, rule.message.clone())?;
        let Some(catalog) =
            super::selected_schema_catalog(root, config, rule, facts, catalog_path(&options))?
        else {
            return Ok(Vec::new());
        };
        let path = facts.catalog_report_path(catalog_path(&options));
        let mut evaluated = evaluate(&compiled, catalog, path);
        evaluated.extend(finish_catalog_allowance(
            &audit,
            usage(&compiled),
            shape_allowance_proven(rule, catalog),
            &selectors,
        ));
        locate_shape_findings(root, config, rule, catalog, path, evaluated)
    })
}

#[cfg(test)]
mod tests;
