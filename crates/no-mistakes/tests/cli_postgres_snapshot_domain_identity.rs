use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use std::path::PathBuf;

#[test]
fn postgres_domain_identity_check_json_snapshot() {
    let catalog = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/issue-6409/fixture");
    let cascade = rules_path(
        "postgres-column-naming",
        "fixture",
        "domain-row-type-cascade",
    );
    assert_saved_fixture(
        "postgres_domain_identity",
        &[
            (
                "matching_catalog",
                catalog.clone(),
                catalog.join(".no-mistakes.yml"),
            ),
            ("catalog_drift", catalog.clone(), catalog.join("drift.yml")),
            (
                "quoted_types",
                catalog.clone(),
                catalog.join("quoted-types.yml"),
            ),
            (
                "row_type_cascade",
                cascade.clone(),
                cascade.join(".no-mistakes.yml"),
            ),
            (
                "renamed_row_type",
                cascade.clone(),
                cascade.join("rename.yml"),
            ),
            (
                "uncertain_row_type",
                cascade.clone(),
                cascade.join("uncertain.yml"),
            ),
            (
                "index_name_collision",
                cascade.clone(),
                cascade.join("index-name.yml"),
            ),
            (
                "ambiguous_base_type",
                cascade.clone(),
                cascade.join("row-base.yml"),
            ),
        ],
    );
}
