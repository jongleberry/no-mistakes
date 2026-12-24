use super::super::view_bounds::{ViewBoundMode, ViewBounds};
use super::super::CompiledOptions;
use super::judge;
use crate::codebase::postgres::SqlStatementFileFacts;
use crate::codebase::rules::empty_replay::Application;
use no_mistakes_postgres_rules::bounded_statements::declared;
use no_mistakes_postgres_rules::names_relation;

/// Judge every statement as if the tables it names existed and had no keys.
pub(in crate::codebase::rules::postgres_bounded_statements) fn needs_table_facts(
    application: &Application<'_>,
    opts: &CompiledOptions,
    statements: &[&SqlStatementFileFacts],
) -> bool {
    let views = ViewBounds::assuming_tables(opts.max_domain_rows);
    statements
        .chunk_by(|left, right| left.path == right.path)
        .any(|file| {
            let source = no_mistakes_rule_kernel::source_access::read_language_source(
                application.sources,
                &file[0].path,
            );
            // A comment belongs to one statement of the file, so all of them count.
            let anchors = judge::statement_anchors(opts, application.catalog, file);
            let plan = declared::plan(source.as_deref(), &anchors);
            file.iter().any(|facts| {
                crate::codebase::postgres::project_sql_bounds(facts, application.catalog)
                    .iter()
                    .filter(|bound| judge::checked(opts, bound))
                    .filter(|bound| {
                        let advised = bound.body.is_some()
                            && opts.materialized_bodies == super::super::bodies::Policy::Advise;
                        let anchor = judge::anchor_line(bound);
                        !advised
                            && !plan
                                .gate(anchor)
                                .is_some_and(|gate| judge::clears(source.as_deref(), anchor, gate))
                    })
                    .any(|bound| {
                        judge::judgment(facts, bound, application.catalog, &views)
                            .offenders
                            .iter()
                            .any(|offender| {
                                application.catalog.view_relation(&offender.table).is_none()
                                    && !settled_by_options(application, opts, &offender.table)
                            })
                    })
            })
        })
}

/// Whether `allow` or a `bounded` view bound already clears `table`, catalog or not.
fn settled_by_options(application: &Application<'_>, opts: &CompiledOptions, table: &str) -> bool {
    let schema = application.config.postgres_catalog.schema.as_deref();
    let names = |configured: &str| names_relation(configured, table, schema.unwrap_or("public"));
    opts.allow
        .entry_objects()
        .any(|(_, object)| object.strip_prefix("table:").is_some_and(names))
        || opts
            .view_bounds
            .iter()
            .any(|(view, mode)| *mode == ViewBoundMode::Bounded && names(view))
}
