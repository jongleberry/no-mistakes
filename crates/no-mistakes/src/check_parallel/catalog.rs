use super::{run_domain_checks, DomainCheckInputs, DomainResults};
use crate::check_runner::AnalysisOptions;
use crate::check_tasks::CheckTask;
use anyhow::Result;
use no_mistakes::codebase::postgres::{catalog_checks, CatalogCheckInputs, CatalogCheckRequest};
use no_mistakes::codebase::rules::RuleFinding;
use no_mistakes::config::v2::NoMistakesConfig;

pub fn run_domain_checks_with_catalogs(
    inputs: DomainCheckInputs<'_>,
    options: &AnalysisOptions,
) -> Result<DomainResults> {
    let Some(projection) = catalog_checks(CatalogCheckInputs {
        root: inputs.root,
        config: inputs.config,
        facts: inputs.facts,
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

fn append_alternate(
    primary: &mut Result<CheckTask<Vec<RuleFinding>>>,
    alternate: Result<CheckTask<Vec<RuleFinding>>>,
    config: &NoMistakesConfig,
) {
    let primary_task = match primary {
        Ok(task) => task,
        Err(_) => return,
    };
    let mut alternate = match alternate {
        Ok(task) => task,
        Err(error) => {
            *primary = Err(error);
            return;
        }
    };
    for finding in primary_task
        .findings
        .iter_mut()
        .chain(&mut primary_task.advisories)
    {
        if config.rule_configured(&finding.rule) {
            finding.message.insert_str(0, "[sql] ");
        }
    }
    for finding in alternate
        .findings
        .iter_mut()
        .chain(&mut alternate.advisories)
    {
        finding.message.insert_str(0, "[database] ");
    }
    primary_task.findings.extend(alternate.findings);
    primary_task.advisories.extend(alternate.advisories);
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

#[cfg(test)]
mod fixture_tests;
