use super::{compile_options, Options};
use crate::empty_replay::{Application, Probe};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_postgres_rules::sql_shape_policy::needs_table_facts;

/// Whether an enabled shape would read a table the replay does not declare.
pub(crate) fn replay_probe(application: &Application<'_>, index: usize) -> anyhow::Result<Probe> {
    let compiled = compile_options(&application.rule.try_rule_options::<Options>()?)?;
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
    let schema = application.config.postgres_catalog.schema.as_deref();
    let needs = |file| {
        needs_table_facts(
            file,
            &compiled,
            application.catalog,
            schema.unwrap_or("public"),
        )
    };
    let read =
        no_mistakes_core::codebase::rules::ts_and_rust_sql_files(files, &compiled.embedded, &view);
    let collected = no_mistakes_core::codebase::rules::prepared_statements(
        &read,
        &sql_paths,
        &compiled.embedded,
        &view,
    )?;
    let mut judged = collected.statements.iter().any(|file| needs(file));
    for file in &collected.embedded {
        let fragments = application
            .facts
            .postgres_fragments(&file.path, &compiled.embedded)?;
        judged |= fragments
            .iter()
            .filter(|fragment| !fragment.is_call_fallback())
            .any(|fragment| needs(&fragment.statements));
    }
    Ok(Probe { sql_paths, judged })
}
