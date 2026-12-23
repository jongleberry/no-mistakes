//! Which invocation a grouped statement position belongs to.

use crate::statements::SqlFactSite;
use crate::EmbeddedSqlCall;

pub(super) fn grouping_identity(
    call: &EmbeddedSqlCall,
    site: &SqlFactSite,
    sql: &str,
    position: (usize, usize),
) -> Option<Vec<u32>> {
    if !matches!(
        site,
        SqlFactSite::BoundStatement(_)
            | SqlFactSite::TransformedExpression(_)
            | SqlFactSite::PlanQuery(_)
    ) {
        return None;
    }
    let identity = call.variants.first()?.invocations.at(sql, position);
    (!identity.is_empty()).then_some(identity)
}
