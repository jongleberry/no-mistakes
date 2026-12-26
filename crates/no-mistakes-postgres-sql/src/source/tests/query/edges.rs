use super::*;
#[test]
fn edge_shapes_keep_visibility_and_completeness_explicit() {
    let facts = facts("query-edge-cases.sql");
    assert!(facts.diagnostics.is_empty(), "{:?}", facts.diagnostics);
    let queries: Vec<_> = facts
        .statements
        .into_iter()
        .filter_map(|s| {
            if let PostgresSqlStatementKind::Select { query } = s.facts {
                Some(query)
            } else {
                None
            }
        })
        .collect();
    assert!(queries[0]
        .exists
        .iter()
        .all(|e| e.context.under_or && !e.context.mandatory));
    assert!(queries[1]
        .equalities
        .iter()
        .any(|e| e.context.under_other && !e.context.mandatory));
    assert_eq!(
        queries[2].equalities[0].right.as_ref().unwrap().resolution,
        PostgresSqlQueryColumnResolution::Unknown
    );
    assert!(queries[3].columns.iter().all(|c| c.relation_id == Some(0)));
    assert_eq!(queries[4].relations.len(), 2);
    assert_eq!(
        queries[5].relations.last().unwrap().column_aliases[0].identity,
        "renamed"
    );
    assert!(queries.iter().any(|q| !q.complete));
    assert_eq!(
        queries.last().unwrap().equalities[0]
            .left
            .as_ref()
            .unwrap()
            .resolution,
        PostgresSqlQueryColumnResolution::Unknown
    );
}

#[test]
fn parser_extensions_keep_projection_limits_and_unsupported_facts_explicit() {
    // Parse a saved fixture with the broader dialect to exercise defensive AST handling.
    // The public source API continues to use PostgreSQL and rejects these syntax extensions.
    let sql = fixture("query-dialect-extensions.sql");
    let ast =
        sqlparser::parser::Parser::parse_sql(&sqlparser::dialect::GenericDialect {}, &sql).unwrap();
    let locations = super::super::super::locations::Locations::new(&sql);
    let queries: Vec<_> = ast
        .iter()
        .filter_map(|s| {
            if let sqlparser::ast::Statement::Query(query) = s {
                Some(super::super::super::query::project(
                    query,
                    &locations,
                    &[],
                    &[],
                ))
            } else {
                None
            }
        })
        .collect();
    assert!(queries[0].complete);
    assert!(queries[1].complete);
    assert!(queries[2..]
        .iter()
        .all(|q| !q.complete && !q.unsupported.is_empty()));
}

#[test]
fn non_postgres_ordering_ast_is_explicitly_unsupported() {
    let sql = fixture("query-ordering-all.sql");
    let ast =
        sqlparser::parser::Parser::parse_sql(&sqlparser::dialect::DuckDbDialect {}, &sql).unwrap();
    let locations = super::super::super::locations::Locations::new(&sql);
    let sqlparser::ast::Statement::Query(query) = &ast[0] else {
        panic!("query fixture");
    };
    let facts = super::super::super::query::project(query, &locations, &[], &[]);
    assert!(!facts.complete);
    assert_eq!(facts.unsupported[0].reason, "ordering form");
}

#[test]
fn unnest_arguments_have_their_own_reads_and_join_bindings() {
    let queries = queries("unnest.sql");
    assert_eq!(queries.len(), 4);
    assert!(queries[..3]
        .iter()
        .all(|q| q.complete && q.unsupported.is_empty()));
    let simple = &queries[0].relations[0];
    assert_eq!(simple.kind, PostgresSqlQueryRelationKind::Unnest);
    assert_eq!(simple.with_ordinality, Some(false));
    assert_eq!(simple.column_aliases[0].identity, "id");
    let joined = &queries[1];
    let [posts, ids, eligible] = joined.relations.as_slice() else {
        panic!("expected three relations")
    };
    assert_eq!(posts.name.as_ref().unwrap().sql, "orchard_posts");
    assert_eq!(
        joined.scopes[posts.scope_id].parent_scope_id,
        Some(ids.scope_id)
    );
    assert_eq!(joined.joins[0].left, [ids.id]);
    assert_eq!(joined.joins[0].right, [eligible.id]);
    assert_eq!(
        joined.equalities[0].right.as_ref().unwrap().relation_id,
        Some(ids.id)
    );
    let picks = &queries[2].relations[0];
    assert_eq!(picks.with_ordinality, Some(true));
    assert!(picks.lateral);
    assert_eq!(picks.column_aliases.len(), 3);
    assert!(!queries[3].complete);
    assert_eq!(queries[3].unsupported[0].reason, "expression form");
}

#[test]
fn lateral_unnest_binds_after_collecting_argument_reads() {
    let queries = queries("lateral-unnest.sql");
    assert_eq!(queries.len(), 11);
    assert!(queries[..4].iter().all(|q| q.complete));
    for (index, table) in [(0, "orchard_posts"), (2, "orchard_labels")] {
        let q = &queries[index];
        let [grove, read, output] = q.relations.as_slice() else {
            panic!("expected grove, argument read and output")
        };
        assert_eq!(read.name.as_ref().unwrap().sql, table);
        assert_eq!(
            q.scopes[read.scope_id].parent_scope_id,
            Some(grove.scope_id)
        );
        assert_eq!(output.scope_id, grove.scope_id);
        assert_eq!(output.kind, PostgresSqlQueryRelationKind::Unnest);
        assert!(output.lateral);
        assert_eq!(q.joins[0].right, [output.id]);
    }
    for q in &queries[1..3] {
        let output = q.relations.last().unwrap();
        assert_eq!(output.with_ordinality, Some(true));
        assert_eq!(
            q.equalities[0].right.as_ref().unwrap().relation_id,
            Some(output.id)
        );
    }
    for q in &queries[4..] {
        assert!(!q.complete);
        assert_eq!(
            q.relations[0].kind,
            PostgresSqlQueryRelationKind::Unsupported
        );
    }
}

#[test]
fn rows_from_keeps_parse_diagnostics_for_both_schemas() {
    let facts = facts("rows-from.sql");
    assert_eq!(facts.diagnostics.len(), 2);
    assert!(facts.statements.is_empty());
}
