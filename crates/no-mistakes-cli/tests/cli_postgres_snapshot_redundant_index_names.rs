use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use super::cli_postgres_snapshot_redundant_index_same_file::RULE;

// Names compare as PostgreSQL reads them: `"Kept"` and `Kept` are two tables,
// `Folded` and `folded` are one. The same holds for columns and schemas.
#[test]
fn postgres_redundant_index_names_check_json_snapshot() {
    let case = |name| {
        (
            name,
            rules_path(RULE, "fixture", name),
            rules_path(RULE, "configs", "folded-names.yml"),
        )
    };
    assert_saved_fixture(
        "postgres_redundant_index_names",
        &[
            case("folded-table-names"),
            case("folded-column-names"),
            case("folded-schema-names"),
        ],
    );
}
