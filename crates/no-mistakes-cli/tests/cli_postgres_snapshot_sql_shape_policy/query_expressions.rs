use super::{assert_saved_fixture, rules_path};

#[test]
fn postgres_sql_shape_policy_query_expressions_check_json_snapshot() {
    let rule = "postgres-sql-shape-policy";
    let cases = [
        (
            "query_expressions",
            "query-expressions",
            rules_path(rule, "configs", "query-expressions.yml"),
        ),
        (
            "count_boolean_columns",
            "count-boolean-columns",
            Default::default(),
        ),
        (
            "count_boolean_scope",
            "count-boolean-columns",
            rules_path(rule, "configs", "count-boolean-scope.yml"),
        ),
    ]
    .map(|(name, fixture, config)| (name, rules_path(rule, "fixture", fixture), config));
    assert_saved_fixture("postgres_sql_shape_policy_query_expressions", &cases);
}

#[test]
fn postgres_session_evidence_check_json_snapshot() {
    let root = rules_path("postgres-sql-shape-policy", "fixture", "session-evidence");
    let observed = root.join("observed");
    assert_saved_fixture(
        "postgres_session_evidence",
        &[
            (
                "guarded_view",
                root.join("catalog-drop"),
                root.join("catalog-drop/guarded-view.yml"),
            ),
            (
                "renamed_view",
                root.join("catalog-drop"),
                root.join("catalog-drop/renamed-view.yml"),
            ),
            (
                "catalog_drop",
                root.join("catalog-drop"),
                root.join("catalog-drop/drop.yml"),
            ),
            (
                "missing_creation_schema",
                root.join("catalog-drop"),
                root.join("catalog-drop/missing.yml"),
            ),
            ("gaps", root.join("pending"), root.join("pending/gaps.yml")),
            ("count", root.clone(), Default::default()),
            ("shadow", root.join("shadow"), Default::default()),
            (
                "incomplete",
                root.join("shadow"),
                root.join("shadow/incomplete.yml"),
            ),
            (
                "incomplete_advise",
                root.join("shadow"),
                root.join("shadow/incomplete-advise.yml"),
            ),
            (
                "incomplete_ignore",
                root.join("shadow"),
                root.join("shadow/incomplete-ignore.yml"),
            ),
            (
                "child_recreation",
                root.join("pending"),
                root.join("pending/child.yml"),
            ),
            (
                "recreation",
                root.join("pending"),
                root.join("pending/recreation.yml"),
            ),
            (
                "ownership_public",
                root.join("pending"),
                root.join("pending/ownership-public.yml"),
            ),
            (
                "ownership_multiple",
                root.join("pending"),
                root.join("pending/ownership-multiple.yml"),
            ),
            (
                "proof",
                root.join("pending"),
                root.join("pending/proof.yml"),
            ),
            (
                "repeated",
                root.join("pending"),
                root.join("pending/repeated.yml"),
            ),
            (
                "ordered",
                root.join("pending"),
                root.join("pending/ordered.yml"),
            ),
            (
                "ambiguous",
                root.join("pending"),
                root.join("pending/ambiguous.yml"),
            ),
            (
                "alternatives",
                root.join("pending"),
                root.join("pending/alternatives.yml"),
            ),
            (
                "rename_public",
                root.join("pending"),
                root.join("pending/public.yml"),
            ),
            (
                "rename_multiple",
                root.join("pending"),
                root.join("pending/multiple.yml"),
            ),
            (
                "rename_off_path",
                root.join("pending"),
                root.join("pending/analyst.yml"),
            ),
            (
                "rename_unknown",
                root.join("pending"),
                root.join("pending/unknown.yml"),
            ),
            (
                "identities",
                root.join("shadow"),
                root.join("shadow/identities.yml"),
            ),
            ("bare", root.join("bare"), Default::default()),
            ("supplement", root.join("supplement"), Default::default()),
            ("pending", root.join("pending"), Default::default()),
            ("copy", root.join("copy"), Default::default()),
            (
                "guards",
                root.join("shadow"),
                root.join("shadow/guards.yml"),
            ),
            (
                "retired",
                root.join("shadow"),
                root.join("shadow/retired.yml"),
            ),
            ("public", root.clone(), root.join("public.yml")),
            ("unspecified", root.clone(), root.join("unspecified.yml")),
            ("commit", root.join("comments"), Default::default()),
            ("unobserved", observed.clone(), Default::default()),
            ("present", observed.clone(), observed.join("present.yml")),
            ("missing", observed.clone(), observed.join("missing.yml")),
        ],
    );
}

#[test]
fn postgres_count_resets_check_json_snapshot() {
    let root =
        rules_path("postgres-sql-shape-policy", "fixture", "session-evidence").join("resets");
    let cases = [
        "drop",
        "temp",
        "rename",
        "replace",
        "columns",
        "edges",
        "discard",
        "view",
        "candidate",
        "skipped",
        "rename-edge",
        "skipped-edge",
        "temp-edge",
        "early-edge",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    assert_saved_fixture("postgres_count_resets", &cases);
}

#[test]
fn postgres_count_followups_check_json_snapshot() {
    let root =
        rules_path("postgres-sql-shape-policy", "fixture", "session-evidence").join("followups");
    let cases = [
        "discard", "temp", "rename", "replace", "namesake", "ancestry", "moves", "database",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    assert_saved_fixture("postgres_count_followups", &cases);
}
