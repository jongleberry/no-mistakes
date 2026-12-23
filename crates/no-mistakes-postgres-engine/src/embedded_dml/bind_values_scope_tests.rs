use crate::{extract_embedded_sql_from_source, EmbeddedSqlOptions};

#[test]
fn stable_member_escape_does_not_poison_another_scopes_legacy_sql_splice() {
    let root = crate::test_support::rule_fixture_root("postgres-bounded-statements")
        .join("../issue-3151-real/fixture");
    let path = root.join("legacy-cross-scope.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let options = EmbeddedSqlOptions::configured("@example/db", &["query".into()]);
    let embedded = extract_embedded_sql_from_source(&path, &source, &options);
    let [call] = embedded.calls.as_slice() else {
        panic!("one saved legacy executor call");
    };
    assert_eq!(
        call.sql_text.as_deref(),
        Some("SELECT role FROM group_members")
    );
    assert!(call.recovered_placeholder_positions.is_empty());
    assert!(call.bound_value_origins.is_empty());
    assert!(call.bound_value_sql.is_none());
}

#[test]
fn private_bind_identity_stays_with_the_rendered_placeholder_and_its_source_file() {
    let path = crate::test_support::rule_fixture_root("postgres-bounded-statements")
        .join("../issue-3151-embedded/fixture/repeated-binding.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let options = EmbeddedSqlOptions::configured("@example/db", &["query".into()])
        .with_trusted_sql_tags(&[crate::TrustedSqlTag {
            module: "@example/db".into(),
            name: "sql".into(),
        }]);
    let facts = extract_embedded_sql_from_source(&path, &source, &options);
    let mut call = facts.calls[0].clone();
    let [(first_line, first_column, first_id), (second_line, second_column, _)] =
        call.bound_value_origins.as_slice()
    else {
        panic!("expected two repeated parameter identities");
    };
    let first = (*first_line, *first_column);
    let second = (*second_line, *second_column);
    let id = *first_id;
    call.sql_source_positions = vec![
        crate::EmbeddedSqlSourcePosition {
            sql_line: first.0,
            sql_column: first.1,
            source_line: call.line,
            source_path: Some(path.clone()),
            inserted_line: None,
        },
        crate::EmbeddedSqlSourcePosition {
            sql_line: second.0,
            sql_column: second.1,
            source_line: call.line,
            source_path: Some(path.with_file_name("imported.ts")),
            inserted_line: None,
        },
    ];
    assert_eq!(super::collect(&call, &path).as_ref(), &[(first, id)].into());

    call.recovered_placeholder_positions
        .retain(|site| *site != first);
    assert!(super::collect(&call, &path).is_empty());

    call.recovered_placeholder_positions.push(first);
    call.bound_value_sql = None;
    assert!(super::collect(&call, &path).is_empty());
}
