use super::{compile_options, scan, Options};
use crate::codebase::rules::empty_replay::{Application, Probe};

/// Whether a selected statement would be judged against tables the replay does not declare.
pub(crate) fn replay_probe(application: &Application<'_>, index: usize) -> anyhow::Result<Probe> {
    let options: Options = application.rule.try_rule_options()?;
    let compiled = compile_options(&options)?;
    let (files, sql_paths) =
        application.globbed_files(&options.include, &options.exclude, &compiled.schema)?;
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
