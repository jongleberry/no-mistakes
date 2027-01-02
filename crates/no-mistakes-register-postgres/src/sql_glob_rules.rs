use super::RuleFinding;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::schema::RuleDef;
use rayon::prelude::*;
use serde::de::DeserializeOwned;
use std::path::{Path, PathBuf};

pub(crate) fn run_sql_rule_with_glob_filters<O: DeserializeOwned + Default, C>(
    context: super::PreparedRuleContext<'_>,
    rule_id: &str,
    compile: impl Fn(&O) -> Result<C> + Sync,
    patterns: impl for<'a> Fn(&'a O) -> (&'a [String], &'a [String]) + Sync,
    scan: impl Fn(
            &Path,
            &C,
            &[PathBuf],
            &SourceStore,
            &dyn SqlFactContext,
            &RuleDef,
        ) -> Result<super::PostgresFindings>
        + Sync,
) -> Result<Vec<RuleFinding>> {
    let super::PreparedRuleContext {
        root,
        config,
        all_files,
        sources,
        facts,
    } = context;
    let observer = no_mistakes_core::diagnostics::current();
    let applications = config.rule_applications(rule_id);
    let multiple = applications.len() > 1;
    let all: Result<Vec<super::PostgresFindings>> = applications
        .into_par_iter()
        .enumerate()
        .map(|(index, rule)| {
            no_mistakes_core::diagnostics::with_observer(observer.clone(), || {
                let opts: O = rule.try_rule_options()?;
                let compiled = compile(&opts)?;
                let files = super::selected_rule_files(root, config, rule, all_files)?;
                let (include, exclude) = patterns(&opts);
                let files = no_mistakes_postgres_rules::sql_glob_rules::filter_files(
                    root, rule_id, files, include, exclude,
                )?;
                let view =
                    if crate::postgres::sql_identifier_syntax::statement_policy::supports(rule_id)
                        && config.effective_rule_analysis(rule)?.effort
                            == no_mistakes_core::config::v2::Effort::Low
                    {
                        Some(
                            facts
                                .for_sql_application_with_advice(index, rule.name.as_deref())
                                .with_low_sql(rule_id),
                        )
                    } else if multiple
                        || rule.name.is_some()
                        || rule_id == super::postgres_bounded_statements::RULE_ID
                            && super::postgres_bounded_statements::application_advice_requested(
                                &rule.options,
                            )
                    {
                        Some(facts.for_sql_application_with_advice(index, rule.name.as_deref()))
                    } else {
                        facts.for_sql_application(index, rule.name.as_deref())
                    };
                scan(
                    root,
                    &compiled,
                    &files,
                    sources,
                    view.as_ref()
                        .map_or(facts as &dyn SqlFactContext, |view| view),
                    rule,
                )
            })
        })
        .collect();
    let findings: super::PostgresFindings = all?.into_iter().flatten().collect();
    Ok(findings.finish())
}
