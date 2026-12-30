use super::compile_options;
use crate::empty_replay::{Application, Probe};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_postgres_rules::required_predicates::needs_partition_facts;

/// Whether `partitionKeys` would read a table the replay does not declare.
pub(crate) fn replay_probe(application: &Application<'_>, index: usize) -> anyhow::Result<Probe> {
    let compiled = compile_options(&application.rule.try_rule_options()?)?;
    let files: Vec<_> = application
        .rule_files()?
        .into_iter()
        .filter(|path| compiled.includes(&relative_slash_path(application.root, path)))
        .collect();
    let sql_paths = no_mistakes_core::codebase::postgres::postgres_sql_paths(
        application.root,
        &files,
        &compiled.schema,
    )?;
    let view = application.view(index)?;
    let read = no_mistakes_core::codebase::rules::ts_and_rust_sql_files(
        files,
        &compiled.policy.embedded,
        &view,
    );
    let judged = no_mistakes_core::codebase::rules::prepared_statements(
        &read,
        &sql_paths,
        &compiled.policy.embedded,
        &view,
    )?
    .statements
    .iter()
    .any(|file| needs_partition_facts(file, &compiled.policy, application.catalog));
    Ok(Probe { sql_paths, judged })
}
