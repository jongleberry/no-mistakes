use super::{CompiledOptions, SchemaCatalog};
use no_mistakes_postgres_engine::EmbeddedSqlCall;
use no_mistakes_rule_kernel::finding::RuleFinding;

use no_mistakes_postgres_engine::statements::SqlFactSite;
pub fn prepared_findings(
    file: &str,
    (call, waived): (&EmbeddedSqlCall, bool),
    statement: &no_mistakes_postgres_engine::SqlStatementFileFacts,
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
    mut emit: impl FnMut(SqlFactSite, RuleFinding),
    unparseable: &mut bool,
) {
    let sql = call.sql_text.as_deref().unwrap();
    // A source marker belongs to this invocation; SQL markers belong only to
    // alternatives that contain them, rather than to a sibling source branch.
    if super::super::directive::has_safe_variant_directive(waived, sql, &opts.safe_directive) {
        return;
    }
    let missing_lock = statement.parse_failed
        || (call.poisoned_member
            && statement
                .variant_locations
                .as_ref()
                .is_some_and(|locations| locations.locking.is_empty()));
    if missing_lock && super::super::directive::contains_for_update(sql) {
        *unparseable = true;
        emit(
            SqlFactSite::Origin,
            super::finding(
                file,
                call.line,
                super::unparseable_message(file, call.line, &opts.safe_directive),
                super::UNPARSEABLE_TARGET,
            ),
        );
        return;
    }
    let locations = statement
        .variant_locations
        .as_ref()
        .expect("prepared variant provenance");
    for (index, lock) in locations.locking.iter().enumerate() {
        for finding in super::lock_findings(file, call, opts, catalog, std::slice::from_ref(lock)) {
            emit(SqlFactSite::Lock(index), finding);
        }
    }
}

#[cfg(test)]
mod tests;
