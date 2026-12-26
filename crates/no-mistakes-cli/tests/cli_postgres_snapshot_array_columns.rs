use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use std::path::PathBuf;

fn repo_rel(rel: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(rel),
    )
}

#[test]
fn postgres_array_columns_check_json_snapshot() {
    let rule = "postgres-array-columns";
    let catalog = "catalog.yml";
    let cases = [
        ("text_array", "orders-tag-names", catalog),
        ("line_disable", "line-disable", catalog),
        ("file_disable", "file-disable", catalog),
        // Messages must not contain stale.
        (
            "uuid_allow_does_not_excuse",
            "orders-tags-and-coupons",
            "allow-coupon.yml",
        ),
        (
            "oauth_redirect_allow",
            "oauth-redirect-uris",
            "allow-oauth.yml",
        ),
        ("enum_elements", "report-types", "allow-enum-migrations.yml"),
        (
            "schema_qualified_enum_array",
            "audit-report-types",
            "allow-enum.yml",
        ),
        (
            "weekday_enum_allowed",
            "weekday-enum",
            "allow-enum-migrations.yml",
        ),
        (
            "schema_less_enum_cannot_allow_a_qualified_domain",
            "unscoped-enum-and-domain",
            "allow-enum.yml",
        ),
        ("weekday_enum", "weekday-enum", catalog),
        ("smallint_element", "sensor-samples", "allow-smallint.yml"),
        (
            "external_enum_domain",
            "external-enum-domain-shadow",
            "allow-enum.yml",
        ),
        (
            "integer_multidimensional_allowed",
            "metric-buckets",
            "allow-integer.yml",
        ),
        ("multidimensional_integer", "metric-buckets", catalog),
        ("spaced_element_type", "label-names", catalog),
        (
            "character_varying_allowed",
            "label-names",
            "allow-character-varying.yml",
        ),
        (
            "mixed_case_uuid",
            "coupon-ids-mixed-case",
            "stored-catalog.yml",
        ),
        ("nested_uuid", "coupon-ids-nested", catalog),
        ("non_array", "orders-note", catalog),
        ("uuid_never_allow", "coupon-ids", catalog),
        ("empty_never_allow", "coupon-ids", "empty-never.yml"),
        ("stale_allow", "accounts-display-name", "stale-allow.yml"),
        ("custom_message", "fail", "custom-message.yml"),
        ("include_misses_catalog", "fail", "include-missing.yml"),
    ]
    .map(|(label, fixture, config)| {
        (
            label,
            rules_path(rule, "fixture", fixture),
            if fixture.ends_with("-disable") {
                rules_path(rule, "fixture", fixture).join(".no-mistakes.yml")
            } else {
                rules_path(rule, "configs", config)
            },
        )
    });
    let mut cases = cases.to_vec();
    cases.insert(
        0,
        (
            "prepared_catalog",
            repo_rel("fixtures/postgres/array-columns/pass"),
            rules_path(rule, "configs", "stored-catalog.yml"),
        ),
    );
    assert_saved_fixture("postgres_array_columns", &cases);
}

#[test]
fn postgres_array_columns_search_path_type_shadow_check_json_snapshot() {
    let root = rules_path(
        "postgres-array-columns",
        "fixture",
        "search-path-type-shadow",
    );
    let cases = [
        ("migration", ".no-mistakes.yml"),
        ("catalog", "catalog.yml"),
        ("scoped_catalog", "scoped.yml"),
        ("cascade", "drop.yml"),
        ("table_shape", "shape.yml"),
        ("table_shape_allowances", "shape-allow.yml"),
    ]
    .map(|(label, config)| (label, root.clone(), root.join(config)));
    assert_saved_fixture("postgres_array_columns_search_path_type_shadow", &cases);
}

#[test]
fn postgres_builtin_array_aliases_check_json_snapshot() {
    let root = rules_path("postgres-array-columns", "fixture", "builtin-array-aliases");
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture(
        "postgres_builtin_array_aliases",
        &[("migration", root, config)],
    );
}

#[test]
fn postgres_builtin_array_type_identity_check_json_snapshot() {
    let root = rules_path(
        "postgres-array-columns",
        "fixture",
        "builtin-array-type-identity",
    );
    let cases = [
        ("brackets", "brackets.yml"),
        ("brackets_catalog", "brackets-catalog.yml"),
        ("conflicts", "conflicts.yml"),
        ("bindings", "bindings.yml"),
        ("widths", "catalog.yml"),
        ("exact_key_types", "keys.yml"),
    ]
    .map(|(label, config)| (label, root.clone(), root.join(config)));
    assert_saved_fixture("postgres_builtin_array_type_identity", &cases);
}
