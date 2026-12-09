use super::base_table;
use crate::statements::extract_sql_statement_facts;
use sqlparser::ast::{Ident, ObjectName, ObjectNamePart};

fn has_table(sql: &str, table: &str) -> bool {
    let facts = extract_sql_statement_facts(sql);
    facts
        .selects
        .iter()
        .any(|select| select.tables.iter().any(|name| name == table))
        || facts
            .updates
            .iter()
            .chain(facts.deletes.iter())
            .any(|group| {
                group
                    .iter()
                    .any(|relation| relation.table.eq_ignore_ascii_case(table))
            })
}

#[test]
fn writes_explain_joins_and_grouped_queries_are_recorded() {
    assert!(has_table(
        "UPDATE events e SET kind = 'x' FROM accounts a WHERE e.id = a.id",
        "events"
    ));
    assert!(has_table(
        "UPDATE events e SET kind = 'x' FROM accounts a JOIN owners o ON o.id = a.id WHERE e.id = a.id",
        "owners"
    ));
    assert!(has_table(
        "DELETE FROM orders USING accounts a WHERE orders.id = a.id",
        "accounts"
    ));
    assert!(has_table(
        "EXPLAIN ANALYZE UPDATE orders SET status = 'paid' WHERE id = 1",
        "orders"
    ));
    assert!(has_table(
        "UPDATE events e SET kind = 'x' FROM (SELECT id FROM accounts) a WHERE e.id = a.id",
        "accounts"
    ));
    assert!(has_table(
        "UPDATE events e SET kind = 'x' FROM (accounts a JOIN owners o ON o.id = a.id) WHERE e.id = a.id",
        "owners"
    ));
    assert!(has_table(
        "SELECT count(*) FROM events GROUP BY account_id",
        "events"
    ));
    assert!(has_table(
        "SELECT count(*) FROM events GROUP BY ALL",
        "events"
    ));
    let grouped = crate::parse_postgres_sql("SELECT count(*) FROM events GROUP BY ALL")
        .expect("GROUP BY ALL");
    let sqlparser::ast::Statement::Query(query) = &grouped[0] else {
        panic!("query");
    };
    let sqlparser::ast::SetExpr::Select(select) = query.body.as_ref() else {
        panic!("select");
    };
    assert!(matches!(
        select.group_by,
        sqlparser::ast::GroupByExpr::All(_)
    ));
    let called = extract_sql_statement_facts("SELECT id FROM events(1) WHERE account_id = 1");
    assert!(!called.parse_failed, "{called:#?}");
    assert!(called.selects.iter().any(|select| {
        select.tables.iter().any(|table| table == "events")
            && select
                .relations
                .iter()
                .all(|relation| relation.table != "events")
    }));
    let listed = extract_sql_statement_facts("SELECT id FROM events WHERE account_id IN (1, 2)");
    assert!(listed.selects[0].relations[0]
        .constrained_columns
        .iter()
        .any(|column| column == "account_id"));
    let constant = extract_sql_statement_facts("SELECT id FROM events WHERE 1 IN (1, 2)");
    assert!(constant.selects[0].relations[0]
        .constrained_columns
        .is_empty());
}

#[test]
fn mixed_proof_or_and_subquery_from_keep_pending_columns() {
    let mixed = extract_sql_statement_facts(
        "SELECT id FROM events e, orders o WHERE e.account_id = 1 OR account_id = 2",
    );
    let events = mixed.selects[0]
        .relations
        .iter()
        .find(|relation| relation.alias.as_deref() == Some("e"))
        .expect("events");
    assert!(events
        .unqualified_columns
        .iter()
        .any(|column| column == "account_id"));
    assert!(!events
        .constrained_columns
        .iter()
        .any(|column| column == "account_id"));
    let between = extract_sql_statement_facts(
        "SELECT id FROM events e, orders o WHERE account_id BETWEEN 1 AND 2",
    );
    assert!(between.selects[0].relations.iter().any(|relation| {
        relation
            .unqualified_columns
            .iter()
            .any(|column| column == "account_id")
    }));
    let derived = extract_sql_statement_facts(
        "SELECT id FROM events, (SELECT 1 AS id) s WHERE account_id = 1",
    );
    assert_eq!(
        derived.selects[0].relations[0].uncertain_unqualified_columns,
        ["account_id"]
    );
    assert!(derived.selects[0].relations.iter().all(|relation| {
        !relation
            .constrained_columns
            .iter()
            .any(|column| column == "account_id")
    }));
    for sql in [
        "SELECT id FROM events e, (SELECT 1 AS id) s WHERE account_id = 1 OR e.account_id = 2",
        "SELECT id FROM events e, (SELECT 1 AS id) s WHERE e.account_id = 1 OR account_id = 2",
        "SELECT id FROM events e, (SELECT 1 AS id) s WHERE account_id = 1 OR account_id = 2",
    ] {
        let or_facts = extract_sql_statement_facts(sql);
        assert_eq!(
            or_facts.selects[0].relations[0].uncertain_unqualified_columns,
            ["account_id"],
            "{sql}"
        );
    }
    let mismatched = extract_sql_statement_facts(
        "SELECT id FROM events e, (SELECT 1 AS id) s WHERE account_id = 1 OR status = 'open'",
    );
    assert!(mismatched.selects[0].relations[0]
        .uncertain_unqualified_columns
        .is_empty());
}

#[test]
fn an_empty_table_name_is_not_a_base_table() {
    let name = ObjectName(vec![ObjectNamePart::Identifier(Ident::new(""))]);
    assert!(base_table(&name, &[]).is_none());
}

#[test]
fn nested_join_outer_alias_preserves_required_predicate_columns() {
    let visible = extract_sql_statement_facts(
        "SELECT * FROM (events e JOIN accounts a ON a.id = e.id) AS e WHERE e.tenant_id = $1",
    );
    assert!(visible.selects[0].relations.iter().all(|relation| relation
        .join_scoped_columns
        .iter()
        .any(|(col, peers, rhs)| col == "tenant_id" && peers.len() == 1 && rhs.is_empty())));

    let hidden = extract_sql_statement_facts(
        "SELECT * FROM (events e JOIN accounts a ON a.id = e.id) AS j WHERE a.tenant_id = $1",
    );
    assert!(hidden.selects[0].relations.iter().all(|relation| {
        !relation
            .unqualified_columns
            .contains(&"tenant_id".to_string())
            && relation.join_scoped_columns.is_empty()
            && !relation
                .constrained_columns
                .contains(&"tenant_id".to_string())
    }));
}

#[test]
fn table_function_output_ownership_uses_declared_column_aliases() {
    let inferred = extract_sql_statement_facts(
        "SELECT e.tenant FROM events AS e(event_id, tenant) CROSS JOIN jsonb_each('{}'::jsonb) AS j WHERE key = 1",
    );
    assert!(inferred.selects[0].relations.iter().any(|relation| {
        relation.table == "events"
            && relation
                .uncertain_unqualified_columns
                .iter()
                .any(|column| column == "key")
    }));

    let declared = extract_sql_statement_facts(
        "SELECT e.tenant FROM events AS e(event_id, tenant) CROSS JOIN jsonb_each('{}'::jsonb) AS j(key, value) WHERE key = 1",
    );
    let events = declared.selects[0]
        .relations
        .iter()
        .find(|relation| relation.table == "events")
        .expect("events");
    assert!(
        events.uncertain_unqualified_columns.is_empty(),
        "{events:?}"
    );
    assert!(events.constrained_columns.is_empty(), "{events:?}");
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
