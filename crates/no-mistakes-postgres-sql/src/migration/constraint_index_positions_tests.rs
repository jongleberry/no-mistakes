use super::extract_migration_facts;

fn constraint_indexes() -> Vec<(String, usize, usize)> {
    let facts = extract_migration_facts(include_str!(
        "../../../../fixtures/rules/postgres-constraint-index-positions/fixture.sql"
    ));
    facts
        .indexes
        .iter()
        .filter(|index| index.name.is_none())
        .map(|index| (index.table_name.clone(), index.line, index.source_order))
        .collect()
}

#[test]
fn constraint_indexes_carry_their_statement_line() {
    let lines: Vec<_> = constraint_indexes()
        .iter()
        .map(|(table, line, _)| (table.clone(), *line))
        .collect();
    assert_eq!(
        lines,
        [
            ("batch_lines".to_string(), 2),
            ("audit_entries".to_string(), 7),
            ("audit_entries".to_string(), 11),
            ("shipment_items".to_string(), 16),
        ]
    );
}

#[test]
fn constraint_indexes_carry_their_statement_order() {
    let orders: Vec<_> = constraint_indexes()
        .iter()
        .map(|(table, _, order)| (table.clone(), *order))
        .collect();
    assert_eq!(
        orders,
        [
            ("batch_lines".to_string(), 1),
            ("audit_entries".to_string(), 2),
            ("audit_entries".to_string(), 3),
            ("shipment_items".to_string(), 5),
        ]
    );
}

#[test]
fn an_earlier_drop_is_not_later_than_the_constraint_index() {
    // The file drops batch_lines at statement 0 before recreating it at
    // statement 1, so the covering index must compare later than the drop.
    let facts = extract_migration_facts(include_str!(
        "../../../../fixtures/rules/postgres-constraint-index-positions/fixture.sql"
    ));
    let drop = facts
        .dropped_tables
        .iter()
        .find(|drop| drop.name == "batch_lines")
        .expect("drop fact");
    let index = facts
        .indexes
        .iter()
        .find(|index| index.table_name == "batch_lines")
        .expect("covering index");
    assert!(
        (index.line, index.source_order) > (drop.line, drop.source_order),
        "covering index at ({}, {}) must be later than the drop at ({}, {})",
        index.line,
        index.source_order,
        drop.line,
        drop.source_order,
    );
}
