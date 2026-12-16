use crate::statements::extract_sql_statement_facts;

fn proven(sql: &str, table: &str, alias: Option<&str>) -> Vec<String> {
    relation(sql, table, alias).0
}

fn pending(sql: &str, table: &str, alias: Option<&str>) -> Vec<String> {
    relation(sql, table, alias).1
}

fn relation(sql: &str, table: &str, alias: Option<&str>) -> (Vec<String>, Vec<String>) {
    let relation = relation_fact(sql, table, alias);
    (
        relation.constrained_columns.clone(),
        relation.unqualified_columns.clone(),
    )
}

fn relation_fact(sql: &str, table: &str, alias: Option<&str>) -> crate::SqlRelationPredicateFact {
    let facts = extract_sql_statement_facts(sql);
    let mut matches = Vec::new();
    for select in &facts.selects {
        matches.extend(select.relations.iter().filter(|relation| {
            same(
                relation.table.as_str(),
                table,
                relation.alias.as_deref(),
                alias,
            )
        }));
    }
    for group in facts.updates.iter().chain(facts.deletes.iter()) {
        matches.extend(group.iter().filter(|relation| {
            same(
                relation.table.as_str(),
                table,
                relation.alias.as_deref(),
                alias,
            )
        }));
    }
    let relation = matches
        .first()
        .unwrap_or_else(|| panic!("{sql} has no {table} {alias:?}: {facts:#?}"));
    (*relation).clone()
}

fn same(table: &str, want_table: &str, alias: Option<&str>, want_alias: Option<&str>) -> bool {
    table.eq_ignore_ascii_case(want_table) && alias == want_alias
}

fn has(columns: &[String], column: &str) -> bool {
    columns.iter().any(|item| item.eq_ignore_ascii_case(column))
}

#[test]
fn invalid_examples_do_not_constrain_the_required_column() {
    assert!(!has(
        &proven("SELECT id FROM events WHERE kind = 'login'", "events", None),
        "account_id"
    ));
    assert!(!has(
        &proven(
            "SELECT e.id FROM events e JOIN accounts a ON a.id = e.owner_id",
            "events",
            Some("e")
        ),
        "account_id"
    ));
    assert!(!has(
        &proven(
            "SELECT id FROM events WHERE account_id = $1 OR kind = 'login'",
            "events",
            None
        ),
        "account_id"
    ));
    assert!(!has(
        &proven("DELETE FROM orders WHERE id = $1", "orders", None),
        "account_id"
    ));
    assert!(has(
        &proven("DELETE FROM orders WHERE id = $1", "orders", None),
        "id"
    ));
    assert!(!has(
        &proven(
            "SELECT o.id FROM orders o JOIN orders p ON p.account_id = $1 WHERE o.id = p.id",
            "orders",
            Some("o")
        ),
        "account_id"
    ));
    assert!(has(
        &proven(
            "SELECT o.id FROM orders o JOIN orders p ON p.account_id = $1 WHERE o.id = p.id",
            "orders",
            Some("p")
        ),
        "account_id"
    ));
}

#[test]
fn valid_examples_constrain_the_column() {
    assert!(has(
        &proven(
            "SELECT id FROM events WHERE account_id = $1",
            "events",
            None
        ),
        "account_id"
    ));
    assert!(has(
        &proven(
            "SELECT id FROM events WHERE account_id = ANY($1::uuid[]) AND kind = 'login'",
            "events",
            None
        ),
        "account_id"
    ));
    assert!(has(
        &proven(
            "SELECT e.id FROM accounts a JOIN events e ON e.account_id = a.id WHERE a.id = $1",
            "events",
            Some("e")
        ),
        "account_id"
    ));
    assert!(has(
        &proven(
            "SELECT id FROM events WHERE (account_id = $1 AND kind = 'a') OR (account_id = $2 AND kind = 'b')",
            "events",
            None
        ),
        "account_id"
    ));
    assert!(has(
        &proven(
            "UPDATE orders SET status = 'paid' WHERE account_id = $1 AND id = $2",
            "orders",
            None
        ),
        "account_id"
    ));
}

#[test]
fn comparisons_between_in_and_either_side_count() {
    assert!(has(
        &proven(
            "SELECT id FROM events WHERE account_id BETWEEN $1 AND $2",
            "events",
            None
        ),
        "account_id"
    ));
    assert!(has(
        &proven(
            "SELECT id FROM events WHERE $1 < account_id",
            "events",
            None
        ),
        "account_id"
    ));
    assert!(has(
        &proven(
            "SELECT id FROM events WHERE account_id IN (SELECT id FROM accounts)",
            "events",
            None
        ),
        "account_id"
    ));
    assert!(has(
        &proven(
            "SELECT o.id FROM orders o WHERE o.account_id >= $1",
            "orders",
            Some("o")
        ),
        "account_id"
    ));
}

#[test]
fn null_like_and_not_equal_do_not_count() {
    for sql in [
        "SELECT id FROM events WHERE account_id IS NULL",
        "SELECT id FROM events WHERE account_id IS NOT NULL",
        "SELECT id FROM events WHERE account_id <> $1",
        "SELECT id FROM events WHERE account_id LIKE $1",
        "SELECT id FROM events WHERE /* account_id = 1 */ kind = 'login'",
    ] {
        assert!(!has(&proven(sql, "events", None), "account_id"), "{sql}");
    }
}

#[test]
fn cte_is_not_the_table_and_schema_qualified_names_match() {
    let cte = extract_sql_statement_facts(
        "WITH events AS (SELECT 1 AS id) SELECT id FROM events WHERE account_id = $1",
    );
    assert!(cte.selects.iter().all(|select| select
        .relations
        .iter()
        .all(|relation| relation.table != "events")));
    assert!(has(
        &proven(
            "SELECT id FROM public.events WHERE account_id = $1",
            "public.events",
            None
        ),
        "account_id"
    ));
}

#[test]
fn insert_select_and_nested_selects_are_separate_facts() {
    let facts = extract_sql_statement_facts(
        "INSERT INTO archive (id) SELECT id FROM events WHERE kind = 'login'",
    );
    let select = facts
        .selects
        .iter()
        .find(|select| select.tables.iter().any(|table| table == "events"))
        .expect("events select");
    assert!(select.in_insert_select);
    assert!(!has(&select.relations[0].constrained_columns, "account_id"));
    let nested = extract_sql_statement_facts(
        "SELECT id FROM accounts WHERE id IN (SELECT id FROM events WHERE kind = 'login')",
    );
    assert!(nested.selects.iter().any(|select| {
        select.tables.iter().any(|table| table == "events")
            && select
                .relations
                .iter()
                .any(|relation| !has(&relation.constrained_columns, "account_id"))
    }));
}

#[test]
fn unqualified_columns_stay_pending_until_a_catalog_can_resolve_them() {
    let sql =
        "SELECT e.id FROM events e JOIN accounts a ON a.id = e.owner_id WHERE account_id = $1";
    assert!(!has(&proven(sql, "events", Some("e")), "account_id"));
    assert!(has(&pending(sql, "events", Some("e")), "account_id"));
}

#[test]
fn updates_and_deletes_are_grouped_per_statement() {
    let facts = extract_sql_statement_facts(
        "UPDATE orders SET status = 'paid' WHERE id = $1; DELETE FROM orders WHERE account_id = $1;",
    );
    assert_eq!(facts.updates.len(), 1);
    assert_eq!(facts.deletes.len(), 1);
    assert!(!has(&facts.updates[0][0].constrained_columns, "account_id"));
    assert!(has(&facts.deletes[0][0].constrained_columns, "account_id"));
}

#[test]
fn unqualified_rhs_in_multi_from_defers_for_catalog_and_rejects_own_alias() {
    let alias_self = "SELECT e.a FROM events e(a, b) JOIN accounts x ON x.id = e.c WHERE e.a = b";
    let facts = extract_sql_statement_facts(alias_self);
    let e = &facts.selects[0].relations[0];
    assert!(!has(&e.constrained_columns, "a"));
    assert!(e.pending_comparisons.is_empty());

    for sql in [
        "SELECT e.id FROM events e JOIN accounts a ON a.id = e.owner_id WHERE e.account_id = account_id",
        "SELECT e.id FROM events e JOIN accounts a ON a.id = e.owner_id WHERE e.account_id = tenant_id",
        "SELECT e.id FROM events e JOIN accounts a ON a.id = e.owner_id WHERE e.account_id BETWEEN $1 AND tenant_id",
        "SELECT e.id FROM events e JOIN accounts a ON a.id = e.owner_id WHERE e.account_id IN (tenant_id, $1)",
        "SELECT e.id FROM events e JOIN accounts a ON a.id = e.owner_id WHERE e.account_id = ANY(tenant_id)",
        "SELECT e.id FROM events e JOIN accounts a ON a.id = e.owner_id WHERE (e.account_id = tenant_id AND e.id = $1) OR (e.account_id = $2)",
    ] {
        let facts = extract_sql_statement_facts(sql);
        let events = facts.selects[0]
            .relations
            .iter()
            .find(|rel| rel.table == "events")
            .unwrap();
        assert!(!has(&events.constrained_columns, "account_id"), "{sql}");
        assert!(
            events
                .pending_comparisons
                .iter()
                .any(|(col, qual, _)| col == "account_id" && *qual),
            "{sql}: {events:#?}"
        );
    }

    let one_branch = extract_sql_statement_facts(
        "SELECT e.id FROM events e JOIN accounts a ON a.id = e.owner_id WHERE e.account_id = tenant_id OR e.id = 1",
    );
    assert!(one_branch.selects[0].relations[0]
        .pending_comparisons
        .is_empty());

    let branches = (0..24)
        .map(|i| format!("(e.tenant_id >= lower_{i} AND e.tenant_id <= upper_{i})"))
        .collect::<Vec<_>>()
        .join(" OR ");
    let many_or = extract_sql_statement_facts(&format!(
        "SELECT e.id FROM events e JOIN filters f ON f.id = e.id WHERE {branches}"
    ));
    let events = many_or.selects[0]
        .relations
        .iter()
        .find(|rel| rel.table == "events")
        .unwrap();
    assert!(events.pending_comparisons.len() <= 8);
}

#[test]
fn aliased_nested_join_hides_child_aliases_and_column_aliases_from_outer_where() {
    let renamed = extract_sql_statement_facts(
        "SELECT * FROM (events j(a, b) JOIN accounts x ON x.id = j.a) AS j(b, a, c, d) WHERE j.b = $1",
    );
    let events_renamed = renamed.selects[0]
        .relations
        .iter()
        .find(|rel| rel.table == "events")
        .unwrap();
    assert!(
        events_renamed.constrained_columns.is_empty()
            && events_renamed.unqualified_columns.is_empty(),
        "{events_renamed:?}"
    );

    let shadowed = extract_sql_statement_facts(
        "SELECT * FROM (events e(a, b) JOIN accounts x ON x.id = e.a) AS j JOIN other e ON e.id = j.a WHERE e.b = $1",
    );
    let events_shadowed = shadowed.selects[0]
        .relations
        .iter()
        .find(|rel| rel.table == "events")
        .unwrap();
    // The local ON binds e.a. The outer e.b belongs only to other.
    assert_eq!(events_shadowed.constrained_columns, ["a"]);
    let other = shadowed.selects[0]
        .relations
        .iter()
        .find(|rel| rel.table == "other")
        .unwrap();
    assert!(has(&other.constrained_columns, "b"), "{other:?}");

    let inner_on = extract_sql_statement_facts(
        "SELECT * FROM (events e JOIN accounts x ON x.id = e.id AND x.tenant_id = $1) AS j WHERE j.id = $2",
    );
    let accounts = inner_on.selects[0]
        .relations
        .iter()
        .find(|rel| rel.table == "accounts")
        .unwrap();
    assert!(
        has(&accounts.constrained_columns, "tenant_id"),
        "{accounts:?}"
    );

    let join_alias_other = extract_sql_statement_facts(
        "SELECT * FROM (events e JOIN accounts a ON a.id = e.account_id) AS j WHERE tenant_id = j.billing_tenant_id",
    );
    let events_other = join_alias_other.selects[0]
        .relations
        .iter()
        .find(|rel| rel.table == "events")
        .unwrap();
    assert!(
        events_other.pending_comparisons.contains(&(
            "tenant_id".to_string(),
            false,
            vec!["billing_tenant_id".to_string()],
        )),
        "{events_other:?}"
    );

    let column_alias_self_ref = extract_sql_statement_facts(
        "SELECT * FROM (events e(tid, other) JOIN accounts a ON a.id = e.tid) AS j WHERE tid = j.other",
    );
    let events_self = column_alias_self_ref.selects[0]
        .relations
        .iter()
        .find(|rel| rel.table == "events")
        .unwrap();
    assert!(
        events_self.pending_comparisons.is_empty(),
        "{events_self:?}"
    );
}

#[test]
fn bare_columns_bound_to_exposed_peer_outputs_are_not_uncertain() {
    let derived = relation_fact(
        "SELECT e.tenant FROM events AS e(event_id, tenant) CROSS JOIN (SELECT 1 AS account_id) AS d WHERE account_id = 42",
        "events",
        Some("e"),
    );
    assert!(derived.constrained_columns.is_empty(), "{derived:?}");
    assert!(derived.unqualified_columns.is_empty(), "{derived:?}");
    assert!(
        derived.uncertain_unqualified_columns.is_empty(),
        "{derived:?}"
    );

    let peer_sql = "SELECT e.tenant FROM events AS e(event_id, tenant) CROSS JOIN other AS o(account_id) WHERE account_id = 42";
    let events = relation_fact(peer_sql, "events", Some("e"));
    assert!(
        events.uncertain_unqualified_columns.is_empty(),
        "{events:?}"
    );
    let other = relation_fact(peer_sql, "other", Some("o"));
    assert!(has(&other.constrained_columns, "account_id"), "{other:?}");

    let owned = relation_fact(
        "SELECT e.tenant FROM events AS e(event_id, account_id) CROSS JOIN (SELECT 1 AS marker) AS d WHERE account_id = 42",
        "events",
        Some("e"),
    );
    assert!(has(&owned.constrained_columns, "account_id"), "{owned:?}");

    let joined = relation_fact(
        "SELECT e.tenant FROM events AS e(event_id, tenant) JOIN (SELECT 42 AS account_id) AS d ON d.account_id = e.event_id WHERE account_id = 42",
        "events",
        Some("e"),
    );
    assert!(
        joined.uncertain_unqualified_columns.is_empty(),
        "{joined:?}"
    );
}

#[test]
fn unknown_or_ambiguous_peer_outputs_keep_bare_columns_uncertain() {
    for sql in [
        "SELECT e.tenant FROM events AS e(event_id, tenant) CROSS JOIN (SELECT 1 AS marker) AS d WHERE account_id = 42",
        "SELECT e.tenant FROM events AS e(event_id, tenant) CROSS JOIN (SELECT * FROM source) AS d WHERE account_id = 42",
        "SELECT e.tenant FROM events AS e(event_id, tenant) CROSS JOIN (SELECT 1 AS account_id, 2 AS account_id) AS d WHERE account_id = 42",
        "SELECT e.tenant FROM events AS e(event_id, tenant) CROSS JOIN (SELECT 1 AS account_id) AS d CROSS JOIN (SELECT 2 AS account_id) AS d2 WHERE account_id = 42",
    ] {
        let events = relation_fact(sql, "events", Some("e"));
        assert!(
            has(&events.uncertain_unqualified_columns, "account_id"),
            "{sql}: {events:?}"
        );
    }
}

#[test]
fn join_on_does_not_bind_later_from_outputs() {
    let events = relation_fact(
        "SELECT e.tenant FROM events AS e(event_id, tenant) JOIN other AS o(x) ON account_id = 42 CROSS JOIN (SELECT 1 AS account_id) AS d",
        "events",
        Some("e"),
    );
    assert!(
        has(&events.uncertain_unqualified_columns, "account_id"),
        "{events:?}"
    );
}

#[test]
fn lateral_output_copies_do_not_prove_positional_alias_constraints() {
    let lateral = relation_fact(
        "SELECT e.aid FROM events AS e(aid) CROSS JOIN LATERAL (SELECT e.aid AS copied_id) AS d WHERE aid = d.copied_id",
        "events",
        Some("e"),
    );
    assert!(!has(&lateral.constrained_columns, "aid"), "{lateral:?}");
    assert!(
        has(&lateral.uncertain_unqualified_columns, "aid"),
        "{lateral:?}"
    );

    let bare_rhs = relation_fact(
        "SELECT e.aid FROM events AS e(aid) CROSS JOIN LATERAL (SELECT e.aid AS copied_id) AS d WHERE aid = copied_id",
        "events",
        Some("e"),
    );
    assert!(
        has(&bare_rhs.uncertain_unqualified_columns, "aid"),
        "{bare_rhs:?}"
    );

    let control = relation_fact(
        "SELECT e.aid FROM events AS e(aid) CROSS JOIN LATERAL (SELECT e.aid AS copied_id) AS d WHERE aid = $1",
        "events",
        Some("e"),
    );
    assert!(has(&control.constrained_columns, "aid"), "{control:?}");
    assert!(
        control.uncertain_unqualified_columns.is_empty(),
        "{control:?}"
    );
}
