use super::{run_domain_checks, DomainCheckInputs, DomainResults};
use crate::check_runner::AnalysisOptions;
use crate::check_tasks::CheckTask;
use anyhow::Result;
use no_mistakes::codebase::postgres::{catalog_checks, CatalogCheckInputs, CatalogCheckRequest};
use no_mistakes::codebase::rules::RuleFinding;
use no_mistakes::config::v2::NoMistakesConfig;

pub fn catalog_checks_requested(config: &NoMistakesConfig, options: &AnalysisOptions) -> bool {
    options.connection_env.is_some()
        || !config.postgres_catalog.allow.is_empty()
        || no_mistakes::codebase::postgres::SCHEMA_CATALOG_RULE_IDS
            .iter()
            .any(|id| config.rule_configured(id))
}

pub fn run_domain_checks_with_catalogs(
    inputs: DomainCheckInputs<'_>,
    options: &AnalysisOptions,
) -> Result<DomainResults> {
    let Some(projection) = catalog_checks(CatalogCheckInputs {
        root: inputs.root,
        config: inputs.config,
        facts: inputs.facts,
        files: inputs.discovered_files,
        sources: &inputs.sources,
        request: CatalogCheckRequest {
            connection_env: options.connection_env.as_deref(),
            conflicts: options.catalog_conflicts,
            treatment: options.catalog_conflict_treatment,
        },
    })?
    else {
        return Ok(run_domain_checks(inputs));
    };
    let mut results = run_domain_checks(DomainCheckInputs {
        config: &projection.config,
        facts: &projection.facts,
        ..inputs.clone()
    });
    if let Some((config, facts)) = projection.alternate {
        let alternate = run_domain_checks(DomainCheckInputs {
            config: &config,
            facts: &facts,
            react_enabled: false,
            queues_enabled: false,
            integration_enabled: false,
            unique_exports_enabled: false,
            ..inputs
        });
        append_alternate(&mut results.2, alternate.2, &config);
        append_alternate(&mut results.5, alternate.5, &config);
    }
    if let Ok(rules) = &mut results.2 {
        merge_schema_gap_findings(rules, projection.findings);
        rules.analysis_warnings.extend(projection.warnings);
        if !projection.errors.is_empty() {
            rules.warning = Some(
                rules
                    .warning
                    .take()
                    .into_iter()
                    .chain(projection.errors)
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
        }
    }
    Ok(results)
}

fn merge_schema_gap_findings(
    rules: &mut CheckTask<Vec<RuleFinding>>,
    schema_gaps: Vec<RuleFinding>,
) {
    if schema_gaps.is_empty() {
        return;
    }
    rules.findings.extend(schema_gaps);
    let sources = std::mem::take(&mut rules.suppression_sources);
    let mut paired: Vec<_> = rules
        .findings
        .drain(..)
        .enumerate()
        .map(|(index, finding)| (finding, sources.get(index).cloned().flatten()))
        .collect();
    paired.sort_by(|left, right| left.0.cmp(&right.0));
    paired.dedup_by(|right, left| left.0 == right.0 && left.1 == right.1);
    let (findings, sources) = paired.into_iter().unzip();
    rules.findings = findings;
    rules.suppression_sources = sources;
}

fn append_alternate(
    primary: &mut Result<CheckTask<Vec<RuleFinding>>>,
    alternate: Result<CheckTask<Vec<RuleFinding>>>,
    config: &NoMistakesConfig,
) {
    let primary_task = match primary {
        Ok(task) => task,
        Err(_) => return,
    };
    let alternate = match alternate {
        Ok(task) => task,
        Err(error) => {
            *primary = Err(error);
            return;
        }
    };
    merge_findings(&mut primary_task.findings, alternate.findings, config);
    merge_findings(&mut primary_task.advisories, alternate.advisories, config);
    primary_task
        .suppression_sources
        .extend(alternate.suppression_sources);
    primary_task.pre_suppressed.extend(alternate.pre_suppressed);
    primary_task
        .analysis_warnings
        .extend(alternate.analysis_warnings);
    if let Some(warning) = alternate.warning {
        primary_task.warning = Some(
            primary_task
                .warning
                .take()
                .into_iter()
                .chain(std::iter::once(warning))
                .collect::<Vec<_>>()
                .join("\n"),
        );
    }
}

fn merge_findings(
    primary: &mut Vec<RuleFinding>,
    mut alternate: Vec<RuleFinding>,
    config: &NoMistakesConfig,
) {
    let observed: std::collections::BTreeSet<_> = alternate.iter().collect();
    let shared: std::collections::BTreeSet<_> = primary
        .iter()
        .filter(|finding| observed.contains(finding))
        .cloned()
        .collect();
    alternate.retain(|finding| !shared.contains(finding));
    for finding in primary.iter_mut() {
        if config.rule_configured(&finding.rule) && !shared.contains(finding) {
            finding.message.insert_str(0, "[sql] ");
        }
    }
    for finding in &mut alternate {
        finding.message.insert_str(0, "[database] ");
    }
    primary.extend(alternate);
}

#[cfg(test)]
mod fixture_tests;
