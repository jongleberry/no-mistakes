use crate::{extract_embedded_sql_from_source, EmbeddedSqlOptions};
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/embedded")
        .join(name)
}

fn read_fixture(name: &str) -> String {
    std::fs::read_to_string(fixture(name)).expect("fixture")
}

#[test]
fn proven_singletons_sync_parent_fields_without_promoting_unknown_residuals() {
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    let source = read_fixture("closed-identifiers-parent-fields.ts");
    let facts = extract_embedded_sql_from_source(
        &fixture("closed-identifiers-parent-fields.ts"),
        &source,
        &options,
    );
    assert_eq!(facts.calls.len(), 3);
    for call in &facts.calls[..2] {
        assert!(!call.is_unanalyzable(), "{call:#?}");
        let [variant] = call.variants.as_slice() else {
            panic!("{call:#?}")
        };
        assert_eq!(
            call.sql_text.as_deref(),
            Some("SELECT id FROM users WHERE id = $1")
        );
        assert_eq!(call.sql_text.as_deref(), Some(variant.sql_text.as_str()));
        assert_eq!(call.sql_source_positions, variant.sql_source_positions);
        assert_eq!(call.sql_source_offsets, variant.sql_source_offsets);
        assert_eq!(
            call.recovered_placeholder_positions,
            variant.recovered_placeholder_positions
        );
        assert_eq!(call.bound_parameters.len(), 1);
        assert!(call.bound_parameters[0].is_some());
    }
    assert!(facts.calls[2].is_unanalyzable(), "{:#?}", facts.calls[2]);
    assert!(facts.calls[2].variants_truncated());
}

#[test]
fn exported_flat_maps_retain_unknown_residuals_in_engine_facts() {
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    let source = read_fixture("closed-identifiers-exported-flat.ts");
    let path = fixture("closed-identifiers-exported-flat.ts");
    let facts = extract_embedded_sql_from_source(&path, &source, &options);
    assert_eq!(facts.calls.len(), 3);
    for call in &facts.calls[..2] {
        assert!(call.is_unanalyzable(), "{call:#?}");
        assert!(!call.variants_truncated(), "{call:#?}");
    }
    assert!(facts.calls[2].is_unanalyzable());
    assert!(facts.calls[2].variants_truncated());
}

#[test]
fn runtime_key_guards_clear_only_checked_union_annotations() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-unbounded-sql-identifier/fixture/runtime-union/src/query.ts",
    );
    let source = std::fs::read_to_string(&path).expect("runtime union fixture");
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    let facts = extract_embedded_sql_from_source(&path, &source, &options);
    assert_eq!(facts.calls.len(), 5);
    for (call, (count, typed)) in
        facts
            .calls
            .iter()
            .zip([(2, false), (1, false), (2, false), (2, true)])
    {
        assert_eq!(call.variants.len(), count, "{call:#?}");
        for variant in &call.variants {
            assert_eq!(variant.type_annotation, typed, "{variant:#?}");
        }
    }
}

fn guard_calls() -> Vec<(usize, bool)> {
    let name = "guard-projections.ts";
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    let facts = extract_embedded_sql_from_source(&fixture(name), &read_fixture(name), &options);
    facts
        .calls
        .iter()
        .map(|call| {
            assert!(!call.variants.is_empty(), "{call:#?}");
            let typed = call.variants[0].type_annotation;
            assert!(call
                .variants
                .iter()
                .all(|variant| variant.type_annotation == typed));
            (call.variants.len(), typed)
        })
        .collect()
}

#[test]
fn guard_projections_compare_cooked_strings() {
    assert_eq!(guard_calls()[..2], [(2, false), (2, false)]);
}

#[test]
fn guard_projections_leave_siblings_unproved() {
    assert_eq!(guard_calls()[2..], [(1, false), (1, true)]);
}

#[test]
fn typed_locals_require_representable_runtime_strings() {
    let name = "guard-locals.ts";
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    let facts = extract_embedded_sql_from_source(&fixture(name), &read_fixture(name), &options);
    assert_eq!(facts.calls.len(), 4);
    assert_eq!(facts.calls[0].variants.len(), 2);
    assert_eq!(facts.calls[2].variants.len(), 1);
    assert!(facts.calls[3].variants.is_empty());
}

#[test]
fn cooked_keys_select_the_runtime_tables() {
    let name = "guard-keys.ts";
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    let facts = extract_embedded_sql_from_source(&fixture(name), &read_fixture(name), &options);
    let tables: Vec<Vec<_>> = facts
        .calls
        .iter()
        .map(|call| {
            let mut names: Vec<_> = call
                .variants
                .iter()
                .map(|variant| variant.sql_text.strip_prefix("SELECT id FROM ").unwrap())
                .collect();
            names.sort_unstable();
            names
        })
        .collect();
    assert_eq!(
        tables,
        [
            vec!["posts", "users"],
            vec!["users"],
            vec!["users"],
            vec!["users"],
            vec!["users"],
            vec!["posts", "users"],
            vec![],
            vec![],
        ]
    );
}

#[test]
fn cooked_escaped_destructure_keys_allow_primitive_tag_reads() {
    let name = "cooked-destructure-tags.ts";
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    let facts = extract_embedded_sql_from_source(&fixture(name), &read_fixture(name), &options);
    assert_eq!(facts.calls.len(), 4, "{:#?}", facts.calls);
    for call in &facts.calls[..2] {
        assert!(!call.is_unanalyzable(), "{call:#?}");
        let texts: Vec<_> = call
            .variants
            .iter()
            .map(|variant| variant.sql_text.as_str())
            .collect();
        assert_eq!(texts, ["SELECT a_id FROM users", "SELECT b_id FROM posts"]);
    }
    for call in &facts.calls[2..] {
        assert!(call.is_unanalyzable(), "{call:#?}");
        assert!(call.variants.is_empty(), "{call:#?}");
    }
}

#[test]
fn helper_arguments_expanded_from_a_type_stay_type_derived() {
    let name = "helper-typed-argument.ts";
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    let facts = extract_embedded_sql_from_source(&fixture(name), &read_fixture(name), &options);
    let marks: Vec<_> = facts
        .calls
        .iter()
        .map(|call| {
            let typed = call.variants.iter().filter(|v| v.type_annotation);
            (call.variants.len(), typed.count())
        })
        .collect();
    assert_eq!(marks, [(2, 2), (2, 0)]);
}
