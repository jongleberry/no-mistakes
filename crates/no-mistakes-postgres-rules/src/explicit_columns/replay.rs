use super::resolve::{resolve_star_target, ResolvedStarTarget};
use super::StarPolicy;
use no_mistakes_postgres_engine::{SchemaCatalog, SqlStatementFileFacts};

/// Whether a `*` in `file` would be measured against a table `catalog` does not describe.
/// Relations listed in `relations` are reported without any table.
pub fn needs_table_facts(
    file: &SqlStatementFileFacts,
    opts: &StarPolicy,
    catalog: &SchemaCatalog,
) -> bool {
    let returning = file.returning_stars.iter().filter(|_| opts.check_returning);
    file.selects
        .iter()
        .flat_map(|select| &select.star_projections)
        .chain(returning)
        .filter(|star| !opts.allows_whole_row(star.within_function.as_deref()))
        .any(|star| {
            let ResolvedStarTarget::Relation(relation) =
                resolve_star_target(star, "SELECT *", opts, catalog)
            else {
                return false;
            };
            crate::relations::unknown_user_table(catalog, &relation)
                && !opts.relations.iter().any(|configured| {
                    super::finding::matches_configured_relation(configured, &relation)
                })
        })
}
