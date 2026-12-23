use super::{compile_options, scan, Options, RULE_ID};
use crate::codebase::rules::empty_replay::{Application, Probe};

/// Whether a selected statement would be judged against tables the replay does not declare.
pub(crate) fn replay_probe(application: &Application<'_>, index: usize) -> anyhow::Result<Probe> {
    let options: Options = application.rule.try_rule_options()?;
    let compiled = compile_options(&options)?;
    let files = no_mistakes_postgres_rules::sql_glob_rules::filter_files(
        application.root,
        RULE_ID,
        application.rule_files()?,
        &options.include,
        &options.exclude,
    )?;
    let sql_paths = crate::codebase::postgres::postgres_sql_paths(
        application.root,
        &files,
        &compiled.schema,
    )?;
    let view = application.view(index)?;
    let statements = crate::codebase::rules::prepared_statements(
        &files,
        &sql_paths,
        &compiled.embedded,
        &view,
    )?
    .statements;
    let judged = scan::needs_table_facts(application, &compiled, &statements);
    Ok(Probe { sql_paths, judged })
}
