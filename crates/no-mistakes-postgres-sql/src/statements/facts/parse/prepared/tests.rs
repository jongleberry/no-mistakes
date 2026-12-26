use super::extract;
use crate::statement_facts::SqlLocationDemand;
use crate::statements::facts::sources::StatementProjection;
use crate::statements::facts::StatementPolicySources;

#[test]
fn opaque_boundary_keeps_parse_failure_after_earlier_bound_placeholder() {
    let sql = "SELECT id FROM ledgers WHERE id = sql_placeholder_1; SELECT id FROM ledgers WHERE; SELECT id FROM ledgers sql_placeholder_1";
    let first = (1, sql.find("sql_placeholder_1").unwrap() as u32 + 1);
    let last = (1, sql.rfind("sql_placeholder_1").unwrap() as u32 + 1);
    let positions = [first, last];

    let without_boundary = extract(
        sql,
        false,
        Some(&positions),
        SqlLocationDemand::Full,
        StatementProjection::Complete,
        StatementPolicySources {
            opaque_sql_prefix: true,
            ..Default::default()
        },
    );
    assert!(without_boundary.parse_failures.is_empty());
    assert!(without_boundary.opaque_prefix_parse_failed);

    let with_boundary = extract(
        sql,
        false,
        Some(&positions),
        SqlLocationDemand::Full,
        StatementProjection::Complete,
        StatementPolicySources {
            opaque_sql_prefix: true,
            opaque_sql_boundary: Some(last),
            ..Default::default()
        },
    );
    assert_eq!(with_boundary.parse_failures.len(), 1);
    assert!(with_boundary.parse_failed);
    assert!(!with_boundary.opaque_prefix_parse_failed);
}
