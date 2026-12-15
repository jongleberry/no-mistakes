use super::{CompiledOptions, SchemaCatalog};
use no_mistakes_postgres_engine::EmbeddedSqlCall;
use no_mistakes_rule_kernel::finding::RuleFinding;

use no_mistakes_postgres_engine::statements::SqlFactSite;
pub fn prepared_findings(
    (file, source): (&str, &str),
    (call, call_start, comments): (&EmbeddedSqlCall, u32, &[(u32, u32)]),
    statement: &no_mistakes_postgres_engine::SqlStatementFileFacts,
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
    mut emit: impl FnMut(SqlFactSite, RuleFinding),
    unparseable: &mut bool,
) {
    let sql = call.sql_text.as_deref().unwrap();
    // A source marker belongs to this invocation; SQL markers belong only to
    // alternatives that contain them, rather than to a sibling source branch.
    if super::super::directive::has_safe_variant_directive(
        source,
        call_start,
        comments,
        sql,
        &opts.safe_directive,
    ) {
        return;
    }
    if statement.parse_failed && super::super::directive::contains_for_update(sql) {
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
