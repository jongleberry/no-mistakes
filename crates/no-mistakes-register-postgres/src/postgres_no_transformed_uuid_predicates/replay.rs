use super::evaluate::Columns;
use super::{compile_options, low, Options};
use crate::empty_replay::{Application, Probe};
use no_mistakes_core::codebase::check_facts::PathMembership;

/// Whether a selected transformed column has an owner only table facts could type.
pub(crate) fn replay_probe(application: &Application<'_>, index: usize) -> anyhow::Result<Probe> {
    let options = compile_options(&application.rule.try_rule_options::<Options>()?)?;
    let low_effort = application
        .config
        .effective_rule_analysis(application.rule)?
        .effort
        == no_mistakes_core::config::v2::Effort::Low;
    let files = application.rule_files()?;
    let sql_paths = no_mistakes_core::codebase::postgres::postgres_sql_paths(
        application.root,
        &files,
        &options.schema,
    )?;
    let files = super::scoped_files(application.root, &options, files, &sql_paths, low_effort);
    let columns =
        Columns::new(application.catalog).with_transformed_joins(options.check_transformed_joins);
    let view = application.view(index)?;
    let selected = PathMembership::new(&files);
    // Low effort scans the files named `.sql` and no other SQL file.
    let read = |path: &std::path::PathBuf| {
        selected.contains(path) && (!low_effort || path.extension().is_some_and(|ext| ext == "sql"))
    };
    let sql_paths: Vec<_> = sql_paths.into_iter().filter(|path| read(path)).collect();
    // Low effort reads application SQL through literal projections, not statements.
    let embedded: &[std::path::PathBuf] = if low_effort { &[] } else { &files };
    let mut judged = no_mistakes_core::codebase::rules::prepared_statements(
        embedded,
        &sql_paths,
        &options.embedded,
        &view,
    )?
    .statements
    .iter()
    .flat_map(|file| &file.transformed_column_uses)
    .any(|use_| columns.needs_table_facts(use_));
    if low_effort && !judged {
        judged = low::unresolved_literals(application, &options, &files, index, &columns)?;
    }
    Ok(Probe { sql_paths, judged })
}
