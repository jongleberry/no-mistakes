use super::base_table;
use crate::statements::extract_sql_statement_facts;
use sqlparser::ast::{Ident, ObjectName, ObjectNamePart};

#[test]
fn an_empty_table_name_is_not_a_base_table() {
    let name = ObjectName(vec![ObjectNamePart::Identifier(Ident::new(""))]);
    assert!(base_table(&name, &[]).is_none());
}

#[test]
fn scalar_subquery_reads_of_lateral_outputs_keep_comparisons_uncertain() {
    let facts = extract_sql_statement_facts(
        "SELECT e.aid FROM events AS e(aid) CROSS JOIN LATERAL (SELECT e.aid AS copied_id) AS d WHERE aid = (SELECT d.copied_id)",
    );
    let events = facts.selects[0]
        .relations
        .iter()
        .find(|relation| relation.table == "events")
        .expect("events");
    assert!(!events.constrained_columns.iter().any(|c| c == "aid"));
    assert!(events
        .uncertain_unqualified_columns
        .iter()
        .any(|c| c == "aid"));
}

#[test]
fn inferred_scalar_function_labels_do_not_prove_peer_ownership() {
    let facts = extract_sql_statement_facts(
        "SELECT e.value FROM events AS e(value) CROSS JOIN (SELECT (SELECT value FROM jsonb_each('{}'::jsonb) LIMIT 1)) AS d WHERE value = 1",
    );
    let events = facts
        .selects
        .iter()
        .flat_map(|select| &select.relations)
        .find(|relation| relation.table == "events")
        .unwrap_or_else(|| panic!("{facts:#?}"));
    assert!(events
        .uncertain_unqualified_columns
        .iter()
        .any(|column| column == "value"));
    assert!(!events.constrained_columns.iter().any(|c| c == "value"));
}

#[test]
fn json_table_output_copies_do_not_prove_constraints() {
    let facts = extract_sql_statement_facts(
        "SELECT e.aid FROM events AS e(aid) CROSS JOIN JSON_TABLE(to_jsonb(e.aid), '$' COLUMNS (copied_id int PATH '$')) AS j(copied_id) WHERE aid = j.copied_id",
    );
    let events = facts
        .selects
        .iter()
        .flat_map(|select| &select.relations)
        .find(|relation| relation.table == "events")
        .expect("events");
    assert!(!events.constrained_columns.iter().any(|c| c == "aid"));
    assert!(events
        .uncertain_unqualified_columns
        .iter()
        .any(|c| c == "aid"));
}

#[test]
fn xml_table_output_copies_do_not_prove_constraints() {
    let facts = extract_sql_statement_facts(
        "SELECT e.aid FROM events AS e(aid) CROSS JOIN XMLTABLE('/r' PASSING CAST(concat('<r>', e.aid, '</r>') AS xml) COLUMNS copied_id int PATH 'text()') AS x(copied_id) WHERE aid = x.copied_id",
    );
    let events = facts
        .selects
        .iter()
        .flat_map(|select| &select.relations)
        .find(|relation| relation.table == "events")
        .expect("events");
    assert!(!events.constrained_columns.iter().any(|c| c == "aid"));
    assert!(events
        .uncertain_unqualified_columns
        .iter()
        .any(|c| c == "aid"));
}

#[test]
fn positional_aliases_name_unlabeled_derived_outputs() {
    let facts = extract_sql_statement_facts(
        "SELECT e.tenant FROM events AS e(event_id, tenant) CROSS JOIN (SELECT 1) AS d(account_id) WHERE account_id = 42",
    );
    let events = facts
        .selects
        .iter()
        .flat_map(|select| &select.relations)
        .find(|relation| relation.table == "events")
        .expect("events");
    assert!(
        events.uncertain_unqualified_columns.is_empty(),
        "{events:?}"
    );
}

#[test]
fn in_subquery_reads_of_lateral_outputs_keep_comparisons_uncertain() {
    let facts = extract_sql_statement_facts(
        "SELECT e.aid FROM events AS e(aid) CROSS JOIN LATERAL (SELECT e.aid AS copied_id) AS d WHERE aid IN (SELECT d.copied_id)",
    );
    let events = facts
        .selects
        .iter()
        .flat_map(|select| &select.relations)
        .find(|relation| relation.table == "events")
        .expect("events");
    assert!(!events.constrained_columns.iter().any(|c| c == "aid"));
    assert!(events
        .uncertain_unqualified_columns
        .iter()
        .any(|c| c == "aid"));
}

#[test]
fn wildcard_derived_widths_stay_opaque_before_positional_aliases() {
    let facts = extract_sql_statement_facts(
        "SELECT e.aid FROM events AS e(aid) CROSS JOIN LATERAL (SELECT v.*, e.aid AS copied_id FROM (VALUES (1, 2)) AS v(x, y)) AS d(x, y) WHERE aid IN (SELECT copied_id)",
    );
    let events = facts
        .selects
        .iter()
        .flat_map(|select| &select.relations)
        .find(|relation| relation.table == "events")
        .expect("events");
    assert!(!events.constrained_columns.iter().any(|c| c == "aid"));
    assert!(events
        .uncertain_unqualified_columns
        .iter()
        .any(|c| c == "aid"));
}

#[test]
fn in_subquery_correlated_base_reads_keep_comparisons_uncertain() {
    let facts = extract_sql_statement_facts(
        "SELECT e.aid FROM events AS e(aid) CROSS JOIN (SELECT 1 AS dummy) AS d WHERE aid IN (SELECT e.aid)",
    );
    let events = facts
        .selects
        .iter()
        .flat_map(|select| &select.relations)
        .find(|relation| relation.table == "events")
        .expect("events");
    assert!(!events.constrained_columns.iter().any(|c| c == "aid"));
    assert!(events
        .uncertain_unqualified_columns
        .iter()
        .any(|c| c == "aid"));

    let independent = extract_sql_statement_facts(
        "SELECT e.aid FROM events AS e(aid) CROSS JOIN (SELECT 1 AS dummy) AS d WHERE aid IN (SELECT 42)",
    );
    let events = independent
        .selects
        .iter()
        .flat_map(|select| &select.relations)
        .find(|relation| relation.table == "events")
        .expect("events");
    assert!(events.constrained_columns.iter().any(|c| c == "aid"));
}
