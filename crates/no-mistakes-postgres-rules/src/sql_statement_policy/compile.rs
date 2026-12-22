use super::{plan_evidence, CompiledOptions, Options, RULE_ID};
use anyhow::Result;
use no_mistakes_postgres_engine::{EmbeddedSqlOptions, PostgresSchemaOptions};
use no_mistakes_postgres_sql::migration::{SUPPORTED_KINDS, TRANSACTION_CONTROL_KINDS};
use no_mistakes_postgres_sql::SqlPolicyClause;
use std::collections::HashSet;

pub fn compile_with_scope<S>(
    opts: &Options,
    scope: impl FnOnce() -> Result<S>,
) -> Result<(S, CompiledOptions)> {
    let mut banned = HashSet::new();
    for value in &opts.banned_statements {
        let kind = value
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_uppercase();
        if kind == "DDL" {
            banned.extend(SUPPORTED_KINDS.iter().map(|kind| (*kind).to_string()));
        } else if kind == "TRANSACTION-CONTROL" {
            banned.extend(
                TRANSACTION_CONTROL_KINDS
                    .iter()
                    .map(|kind| (*kind).to_string()),
            );
        } else if SUPPORTED_KINDS.contains(&kind.as_str())
            || TRANSACTION_CONTROL_KINDS.contains(&kind.as_str())
        {
            banned.insert(kind);
        } else {
            anyhow::bail!("{RULE_ID}: unknown bannedStatements kind or group `{value}`");
        }
    }
    let clauses = opts
        .banned_clauses
        .iter()
        .map(|value| {
            SqlPolicyClause::from_name(value)
                .ok_or_else(|| anyhow::anyhow!("{RULE_ID}: unknown bannedClauses entry `{value}`"))
        })
        .collect::<Result<_>>()?;
    let plan_evidence = opts
        .plan_evidence
        .as_ref()
        .map(plan_evidence::compile)
        .transpose()?;
    let raw_sql_exempt_calls = super::raw_sql::compile_exempt_calls(&opts.raw_sql_exempt_calls)?;
    let scope = scope()?;
    let compiled = CompiledOptions {
        clauses,
        single_statement_transactions: opts.single_statement_transactions,
        plan_evidence,
        report_raw_sql_literals: opts.report_raw_sql_literals,
        raw_sql_exempt_calls,
        schema: PostgresSchemaOptions {
            sql_include: no_mistakes_postgres_sql::sql_include_policy::effective_sql_include(
                &opts.sql_include,
                opts.sql_include_locked,
            ),
        },
        banned,
        settings: opts
            .banned_settings
            .iter()
            .map(|name| name.trim().to_ascii_lowercase())
            .collect(),
        embedded: {
            let embedded =
                EmbeddedSqlOptions::configured(&opts.import_specifier, &opts.executor_names)
                    .with_extra_executor_names(opts.extra_executor_names.as_deref())
                    .with_exclude_executor_names(&opts.exclude_executor_names)
                    .with_scoped_executors(&opts.executor_factory_names, &opts.executor_type_names)
                    .with_trusted_sql_tags(&opts.trusted_sql_tags);
            if opts.report_raw_sql_literals {
                embedded.with_exact_constant_origins()
            } else {
                embedded
            }
        },
        fail_unanalyzable: no_mistakes_postgres_engine::rule_options::fail_unanalyzable_sql(
            RULE_ID,
            &opts.unanalyzable_sql,
        )?,
        advise_unanalyzable: opts.unanalyzable_sql.trim().eq_ignore_ascii_case("advise"),
    };
    if let Some(plan) = &compiled.plan_evidence {
        if plan.has_scenarios() {
            anyhow::ensure!(
                compiled.embedded.selects_executors(),
                "{RULE_ID} option planEvidence.embeddedScenarios requires configured executors"
            );
        } else if plan.has_manifests() {
            anyhow::ensure!(
                compiled.embedded.selects_executors(),
                "{RULE_ID} option planEvidence.scenarioManifests requires configured executors"
            );
        }
    }
    Ok((scope, compiled))
}
