use super::{compile_options, Options};
use crate::codebase::rules::empty_replay::{Application, Probe};
use anyhow::Result;
use no_mistakes_postgres_rules::explicit_columns::{evaluate_file_fragments, needs_table_facts};

/// Whether a selected `*` expands a table the replay does not declare.
pub(crate) fn replay_probe(application: &Application<'_>, index: usize) -> Result<Probe> {
    let options: Options = application.rule.try_rule_options()?;
    let compiled = compile_options(&options)?;
    let (files, sql_paths) =
        application.globbed_files(&options.include, &options.exclude, &compiled.schema)?;
    let view = application.view(index)?;
    let collected = crate::codebase::rules::prepared_statements(
        &files,
        &sql_paths,
        &compiled.policy.embedded,
        &view,
    )?;
    let mut judged = collected
        .statements
        .iter()
        .any(|file| needs_table_facts(file, &compiled.policy, application.catalog));
    for file in collected.embedded {
        judged |= evaluate_file_fragments(
            application.root,
            file,
            application.sources,
            &compiled.policy,
            application.catalog,
        )
        .is_some_and(|evaluation| evaluation.needs_table_facts);
    }
    Ok(Probe { sql_paths, judged })
}
