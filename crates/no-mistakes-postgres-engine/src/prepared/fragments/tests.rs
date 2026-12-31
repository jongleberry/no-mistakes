use crate::{EmbeddedSqlOptions, TrustedSqlTag};
use std::{path::PathBuf, sync::Arc};

#[test]
fn a_clause_only_fragment_keeps_its_limit() {
    for sql in [
        " ORDER BY id LIMIT 500",
        "ORDER\nBY id LIMIT 500",
        "-- page\nORDER BY id LIMIT 500",
        "/* page */ ORDER /* split */ BY id LIMIT 500",
        "LIMIT 20",
        " order by id FETCH FIRST 5 ROWS ONLY",
        "OFFSET 10 LIMIT 5",
    ] {
        assert_eq!(
            super::statement_facts(sql, &[], false, false)
                .0
                .limit_uses
                .len(),
            1,
            "{sql}"
        );
    }
    // A predicate fragment is unchanged, and a word that merely starts like a clause is one.
    assert!(super::statement_facts("AND id > $1", &[], false, false)
        .0
        .limit_uses
        .is_empty());
    assert!(super::statement_facts("limit_at > $1", &[], false, false)
        .0
        .limit_uses
        .is_empty());
}

#[test]
fn query_tail_detection_requires_real_keywords() {
    for sql in ["/*", "ORDER wrong", "\"LIMIT\" 5", "5 LIMIT 2"] {
        assert!(!super::parse::starts_with_clause(sql, false), "{sql}");
    }
}

#[test]
fn fragment_origin_metadata_does_not_change_the_public_debug_surface() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-sql-shape-policy/variants/fragment-overlap/src/query.ts",
    );
    let source = std::fs::read_to_string(&path).unwrap();
    let embedded = crate::extract_embedded_sql_from_source(
        &path,
        &source,
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    );
    assert!(embedded
        .fragment_variants
        .iter()
        .any(|values| !values.is_empty()));
    let mut without_origins = embedded.clone();
    without_origins.fragment_variants.clear();
    assert_eq!(format!("{embedded:?}"), format!("{without_origins:?}"));
    assert_eq!(format!("{embedded:#?}"), format!("{without_origins:#?}"));
}

#[test]
fn finite_where_fragment_projections_keep_a_valid_select_context() {
    let profile = EmbeddedSqlOptions::configured("@example/db", &[]).with_trusted_sql_tags(&[
        crate::TrustedSqlTag {
            module: "@example/db".into(),
            name: "sql".into(),
        },
    ]);
    for name in ["finite-fragments-good", "finite-fragments-bad"] {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
            "../../test-cases/rules/postgres-sql-shape-policy/variants/{name}/src/query.ts",
        ));
        let source = std::fs::read_to_string(&path).unwrap();
        let embedded = crate::extract_embedded_sql_from_source(&path, &source, &profile);
        let prepared = super::collect(&embedded);
        assert_eq!(prepared.len(), 2, "{name}");
        assert!(
            prepared
                .iter()
                .all(|fragment| !fragment.statements.parse_failed),
            "{name}"
        );
        assert_eq!(
            prepared
                .iter()
                .map(|fragment| fragment.statements.function_calls.len())
                .sum::<usize>(),
            usize::from(name.ends_with("bad")),
            "{name}"
        );
    }
}

#[test]
fn balanced_fragment_choices_isolate_the_sixteen_version_cap() {
    let profile = EmbeddedSqlOptions::configured("@example/db", &[]).with_trusted_sql_tags(&[
        crate::TrustedSqlTag {
            module: "@example/db".into(),
            name: "sql".into(),
        },
    ]);
    for (name, versions) in [
        ("finite-fragments-boundary", 16),
        ("finite-fragments-cap", 0),
    ] {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
            "../../test-cases/rules/postgres-sql-shape-policy/variants/{name}/src/query.ts",
        ));
        let source = std::fs::read_to_string(&path).unwrap();
        let embedded = crate::extract_embedded_sql_from_source(&path, &source, &profile);
        assert_eq!(embedded.calls.len(), 1, "{name}");
        let call = &embedded.calls[0];
        assert_eq!(call.variants.len(), versions, "{name}");
        assert_eq!(call.is_unanalyzable(), versions == 0, "{name}");
        assert_eq!(embedded.fragment_variants[0].len(), versions, "{name}");
        assert_eq!(super::collect(&embedded).len(), versions, "{name}");
    }
}

#[test]
fn executed_fragment_filter_matches_contributors_and_physical_sql_origins() {
    let profile = EmbeddedSqlOptions::configured("@example/db", &[]).with_trusted_sql_tags(&[
        TrustedSqlTag {
            module: "@example/db".into(),
            name: "sql".into(),
        },
    ]);
    for (name, expected_lines, receiver) in [
        ("executed-complete-reuse", vec![2, 3], "unrelated.append"),
        ("executed-complete-owned", vec![2, 3], "unrelated.append"),
        ("executed-complete-origin", vec![3], "own.append"),
        ("executed-complete-helper-owned", vec![], "input.append"),
        (
            "executed-complete-helper-reuse",
            vec![9, 4],
            "unrelated.append",
        ),
    ] {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
            "../../test-cases/rules/postgres-sql-shape-policy/variants/{name}/src/query.ts",
        ));
        let source = std::fs::read_to_string(&path).unwrap();
        let facts = crate::extract_embedded_sql_from_source(&path, &source, &profile);
        assert_eq!(facts.calls.len(), 1, "{name}");
        assert_eq!(facts.calls[0].variants.len(), 2, "{name}");
        let prepared = super::collect(&facts);
        assert_eq!(
            prepared
                .iter()
                .map(|fragment| fragment.line)
                .collect::<Vec<_>>(),
            expected_lines,
            "{name}"
        );
        let site = source.find(receiver).unwrap() as u32;
        assert!(
            prepared
                .iter()
                .all(|fragment| fragment.append_site == Some(site)),
            "{name}"
        );
        assert!(
            prepared
                .iter()
                .all(|fragment| !fragment.statements.parse_failed),
            "{name}"
        );
    }
}

fn trusted(options: EmbeddedSqlOptions) -> EmbeddedSqlOptions {
    options.with_trusted_sql_tags(&[crate::TrustedSqlTag {
        module: "@example/db".into(),
        name: "sql".into(),
    }])
}

#[test]
fn builder_fragments_retain_marker_positions_across_cache_keys_and_wrappers() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-sql-shape-policy/fixture/builder-fragment-provenance/src/fragments.mts",
    );
    let source = std::fs::read_to_string(&path).unwrap();
    let embedded = crate::extract_embedded_sql_from_source(
        &path,
        &source,
        &trusted(EmbeddedSqlOptions::default()),
    );
    assert_eq!(embedded.fragments.len(), 3);
    assert_eq!(
        embedded.fragments[0].sql_text,
        embedded.fragments[1].sql_text
    );
    assert_ne!(
        embedded.fragments[0].recovered_placeholder_positions,
        embedded.fragments[1].recovered_placeholder_positions
    );

    let prepared = super::collect(&embedded);
    assert_eq!(prepared.len(), 3);
    assert!(!Arc::ptr_eq(
        &prepared[0].statements,
        &prepared[1].statements
    ));
    let has_id_cursor = |fragment: &super::PreparedSqlFragment| {
        fragment.statements.sweeps.iter().any(|sweep| {
            sweep
                .conjuncts
                .iter()
                .any(|conjunct| conjunct.cursor_columns == ["id"])
        })
    };
    assert!(has_id_cursor(&prepared[0]));
    assert!(!has_id_cursor(&prepared[1]));
    assert!(has_id_cursor(&prepared[2]));
}

#[test]
fn executed_sql_suppression_matches_marker_provenance() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-sql-shape-policy/fixture/builder-fragment-provenance/src/executed-fragment.mts",
    );
    let source = std::fs::read_to_string(&path).unwrap();
    let embedded = crate::extract_embedded_sql_from_source(
        &path,
        &source,
        &trusted(EmbeddedSqlOptions::configured("", &["query".to_string()])),
    );
    let executed = embedded
        .calls
        .iter()
        .find(|call| {
            call.sql_text
                .as_deref()
                .is_some_and(|sql| sql.contains("sql_placeholder_1"))
        })
        .expect("fixture query should be recovered");
    let fragment = embedded
        .fragments
        .iter()
        .find(|fragment| {
            fragment.sql_text == executed.sql_text
                && fragment.recovered_placeholder_positions
                    != executed.recovered_placeholder_positions
        })
        .expect("same-text builder fragment should be recovered");
    let fragment_line = fragment.line;
    let prepared = super::collect(&embedded);
    assert!(prepared
        .iter()
        .any(|prepared_fragment| prepared_fragment.line == fragment_line));

    // A call with identical recovered text and positions suppresses the corresponding fragment.
    let mut duplicate_call = executed.clone();
    duplicate_call.sql_text = fragment.sql_text.clone();
    duplicate_call.recovered_placeholder_positions =
        fragment.recovered_placeholder_positions.clone();
    let mut duplicate_facts = embedded.clone();
    duplicate_facts.calls.push(duplicate_call);
    let after_deduplication = super::collect(&duplicate_facts);
    assert_eq!(after_deduplication.len(), 1);
    assert!(!after_deduplication
        .iter()
        .any(|prepared_fragment| prepared_fragment.line == fragment_line));
    let independent_line = source
        .lines()
        .position(|line| line.contains("FROM audit_log"))
        .unwrap()
        + 1;
    assert_eq!(after_deduplication[0].line as usize, independent_line);
}

#[test]
fn fragment_origin_maps_unique_tokens_and_rejects_ambiguous_text() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-offset/fixture/assembled-origin/query.ts",
    ));
    let sql = " FROM café\n ORDER BY id OFFSET 10";
    let unique = super::locations::FragmentOrigin {
        span: (0, source.find("const ambiguous").unwrap() as u32),
        sql: sql.into(),
        prefix_size: "SELECT".len(),
    };
    assert_eq!(unique.position(source, 1, 8), source.find("FROM"));
    assert_eq!(unique.position(source, 2, 14), source.find("OFFSET 10"));
    assert_eq!(unique.position(source, 1, 1), None);
    assert_eq!(unique.position(source, 0, 8), None);
    let mid_character = source.find('é').unwrap() as u32 + 1;
    let misaligned = super::locations::FragmentOrigin {
        span: (mid_character, unique.span.1),
        sql: sql.into(),
        prefix_size: unique.prefix_size,
    };
    assert_eq!(misaligned.position(source, 1, 8), None);
    assert_eq!(unique.position(source, 3, 1), None);
    assert_eq!(unique.position(source, 2, 80), None);
    let ambiguous = super::locations::FragmentOrigin {
        span: (unique.span.1, source.len() as u32),
        sql: " OFFSET 20".into(),
        prefix_size: 0,
    };
    assert_eq!(ambiguous.position(source, 1, 2), None);
    let wrong_span = super::locations::FragmentOrigin {
        span: unique.span,
        ..ambiguous
    };
    assert_eq!(wrong_span.position(source, 1, 2), None);
}

#[test]
fn fragment_byte_origins_require_a_statement_location_projection() {
    use crate::{SqlByteOrigins, SqlStatementFileFacts};

    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-offset/fixture/assembled-origin/query.ts",
    ));
    let offset = source.find("OFFSET 10").unwrap();
    let sql = &source[offset..offset + "OFFSET 10".len()];
    let origins =
        SqlByteOrigins::from((offset as u32..(offset + sql.len()) as u32).collect::<Vec<_>>());
    assert!(
        super::locations::collect(&SqlStatementFileFacts::default(), sql, sql, &origins, 0,)
            .is_empty()
    );
}

#[test]
fn fragment_positions_fall_back_to_the_unique_authored_span() {
    use crate::statements::SqlFactSite;

    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-offset/fixture/assembled-origin/query.ts",
    ));
    let start = source.find('`').unwrap() + 1;
    let end = start + source[start..].find('`').unwrap();
    let sql = &source[start..end];
    let (statements, wrapped) = super::statement_facts(sql, &[], true, true);
    assert!(!statements.parse_failed);
    let fragment = super::PreparedSqlFragment {
        line: 1,
        original_line: 1,
        append_site: None,
        sql: sql.into(),
        statements: Arc::new(statements),
        enumerated: false,
        returned: false,
        executor_lines: Vec::new(),
        synthetic_context: true,
        origin: Some(super::locations::FragmentOrigin {
            span: (start as u32, end as u32),
            sql: sql.into(),
            prefix_size: wrapped.len() - sql.len(),
        }),
        physical_sites: Default::default(),
    };
    let offset = SqlFactSite::Offset(0);
    assert_eq!(
        fragment.fragment_source_position(Some(source), offset.clone()),
        source.find("OFFSET 10"),
    );
    assert_eq!(
        fragment.fragment_source_position(None, offset.clone()),
        None
    );
    assert_eq!(
        fragment.fragment_source_position(Some(source), SqlFactSite::Offset(1)),
        None
    );
    let missing_origin = super::PreparedSqlFragment {
        origin: None,
        ..fragment
    };
    assert_eq!(
        missing_origin.fragment_source_position(Some(source), offset),
        None
    );
}

#[test]
fn fragment_executor_suppression_requires_a_directive_on_every_call() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-offset/fixture/assembled-fragment-suppression/query.ts",
    ));
    let call_line = |text| {
        u32::try_from(source.lines().position(|line| line.trim() == text).unwrap() + 1).unwrap()
    };
    let suppressed_call = call_line("return query(statement);");
    let shape_call = call_line("return query(");
    let mut fragment = super::PreparedSqlFragment {
        line: 1,
        original_line: 1,
        append_site: None,
        sql: "".into(),
        statements: Arc::default(),
        enumerated: false,
        returned: false,
        executor_lines: vec![suppressed_call],
        synthetic_context: false,
        origin: None,
        physical_sites: Default::default(),
    };
    let rule = "postgres-no-offset";
    assert_eq!(
        fragment.suppressed_executor_line(Some(source), rule),
        Some(suppressed_call as usize),
    );
    assert_eq!(fragment.suppressed_executor_line(None, rule), None);
    fragment.executor_lines.push(shape_call);
    assert_eq!(fragment.suppressed_executor_line(Some(source), rule), None);
    fragment.executor_lines.clear();
    assert_eq!(fragment.suppressed_executor_line(Some(source), rule), None);
}

#[test]
fn optional_extraction_preserves_every_existing_statement_field() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-bounded-statements/fixture/prepared-demand/queries.sql"
    ));
    let enabled = crate::extract_sql_statement_facts(sql);
    let baseline = crate::statements::extract_sql_statement_facts_with_bounds(sql, false);
    assert_eq!(enabled.bounds.len(), 3);
    assert!(baseline.bounds.is_empty());
    let mut without_bounds = enabled;
    without_bounds.bounds.clear();
    assert_eq!(without_bounds, baseline);
}

#[test]
fn imported_constant_fragment_text_publishes_placeholders() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-lock-inventory/fixture/imported-constant-holes/src/uses.mts",
    );
    let source = std::fs::read_to_string(&path).unwrap();
    let embedded = crate::extract_embedded_sql_from_source(
        &path,
        &source,
        &trusted(EmbeddedSqlOptions::configured(
            "@example/db",
            &["query".to_string()],
        )),
    );
    assert!(embedded.fragments.iter().any(|fragment| {
        fragment.sql_text.as_deref()
            == Some("SELECT id FROM members WHERE age_ms > sql_placeholder_1 FOR UPDATE")
    }));
    assert!(embedded.fragments.iter().any(|fragment| {
        fragment.sql_text.as_deref()
            == Some("SELECT id FROM members WHERE age_ms > sql_placeholder_1")
    }));
    let no_marker = |sql: &str| !crate::embedded::helpers::sentinel::contains(sql);
    assert!(embedded
        .fragments
        .iter()
        .all(|fragment| { fragment.sql_text.as_deref().is_none_or(no_marker) }));
    assert!(
        embedded.fragment_variants.iter().flatten().next().is_some(),
        "the marker sweep is vacuous without a variant"
    );
    assert!(embedded
        .fragment_variants
        .iter()
        .flatten()
        .all(|variant| no_marker(&variant.sql_text)));
    let mut call_pieces = embedded
        .call_fragments
        .values()
        .flatten()
        .chain(&embedded.param_append_fragments)
        .chain(&embedded.runtime_loop_appends);
    assert!(call_pieces.all(|fragment| {
        no_marker(&fragment.sql) && fragment.context_sql.as_deref().is_none_or(no_marker)
    }));
    let object_fragments = embedded
        .object_queries
        .values()
        .flat_map(|query| &query.arms)
        .flat_map(|arm| &arm.fragments)
        .map(|fragment| fragment.sql.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        object_fragments,
        ["SELECT id FROM members WHERE age_ms > sql_placeholder_1"]
    );
}
