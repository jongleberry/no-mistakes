use super::{run_selected_domains, DomainCheckInputs, DomainResults};
use crate::check_runner::AnalysisOptions;
use crate::check_tasks::CheckTask;
use anyhow::Result;
use no_mistakes::codebase::postgres::{
    catalog_checks, CatalogCheckInputs, CatalogCheckProjection, CatalogCheckRequest,
};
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
    begin(inputs, options, None)
}

pub(crate) fn begin(
    inputs: DomainCheckInputs<'_>,
    options: &AnalysisOptions,
    pending: Option<&mut Option<super::Pending>>,
) -> Result<DomainResults> {
    let full_run = options.only.is_empty() && options.skip.is_empty();
    let run_domain_checks = |inputs| run_selected_domains(inputs, full_run);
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
        if let Some(slot) = pending.filter(|_| {
            inputs.dependency_graph.is_some()
                && inputs.session.partial_checks_enabled()
                && super::GraphStage::can_stage(inputs.config)
        }) {
            return Ok(super::run_batch(
                inputs,
                full_run,
                Some(slot.insert(super::Pending::default())),
            ));
        }
        return Ok(run_domain_checks(inputs));
    };
    record_skipped_application_gaps(&inputs, &projection)?;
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
        if !projection.unresolved.is_empty() {
            rules
                .suppression_sources
                .extend(std::iter::repeat_n(None, projection.unresolved.len()));
            rules.findings.extend(projection.unresolved);
        }
        rules.analysis_warnings.extend(projection.warnings);
        rules
            .analysis_warnings
            .extend(projection.facts.deferred_postgres_warnings());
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

fn record_skipped_application_gaps(
    inputs: &DomainCheckInputs<'_>,
    projection: &CatalogCheckProjection,
) -> Result<()> {
    for (index, (rule, effective)) in inputs
        .config
        .rules
        .iter()
        .zip(&projection.config.rules)
        .enumerate()
    {
        if rule.enabled
            && !effective.enabled
            && !projection
                .alternate
                .as_ref()
                .is_some_and(|(config, _)| config.rules[index].enabled)
        {
            inputs.session.record_rule_application_analysis_gaps(
                inputs.root,
                inputs.config,
                rule,
                inputs.discovered_files,
            )?;
        }
    }
    Ok(())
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
    CatalogCheckProjection::merge_alternate_findings(
        &mut primary_task.findings,
        alternate.findings,
        config,
    );
    CatalogCheckProjection::merge_alternate_findings(
        &mut primary_task.advisories,
        alternate.advisories,
        config,
    );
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
