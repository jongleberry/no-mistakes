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

#[test]
fn postgres_redundant_index_identical_check_json_snapshot() {
    let fixture = |name| rules_path(RULE, "fixture", name);
    assert_saved_fixture(
        "postgres_redundant_index_identical",
        &[
            (
                "sql",
                fixture("identical"),
                fixture("identical").join(".no-mistakes.yml"),
            ),
            (
                "catalog",
                fixture("identical"),
                fixture("identical").join("catalog.yml"),
            ),
            (
                "sql_controls",
                fixture("identical-controls"),
                fixture("identical-controls").join(".no-mistakes.yml"),
            ),
            (
                "catalog_controls",
                fixture("identical-controls"),
                fixture("identical-controls").join("catalog.yml"),
            ),
        ],
    );
}

#[test]
fn postgres_redundant_index_creation_replay_check_json_snapshot() {
    let cases = [
        "shared-blocker",
        "replay-causes",
        "identical-do",
        "identical-call",
        "identical-function",
        "identical-renames",
        "pairs-forward",
        "identical-replay",
        "identical-transactions",
    ]
    .map(|name| {
        let root = rules_path(RULE, "fixture", name);
        let config = root.join(".no-mistakes.yml");
        (name, root, config)
    });
    assert_saved_fixture("postgres_redundant_index_creation_replay", &cases);
}

#[test]
fn postgres_migration_replay_guards_check_json_snapshot() {
    let cases = [
        ("postgres-fk-index", "skipped-inline-fk"),
        (RULE, "predicate-functions"),
    ]
    .map(|(rule, name)| {
        let root = rules_path(rule, "fixture", name);
        let config = root.join(".no-mistakes.yml");
        (name, root, config)
    });
    assert_saved_fixture("postgres_migration_replay_guards", &cases);
}

#[test]
fn postgres_expression_ordering_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "expression-ordering");
    assert_saved_fixture(
        "postgres_expression_ordering",
        &[
            ("sql", root.clone(), root.join(".no-mistakes.yml")),
            ("catalog", root.clone(), root.join("catalog.yml")),
        ],
    );
}

#[test]
fn postgres_prefix_peers_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "prefix-peers");
    assert_saved_fixture(
        "postgres_prefix_peers",
        &[
            ("sql", root.clone(), root.join(".no-mistakes.yml")),
            ("catalog", root.clone(), root.join("catalog.yml")),
        ],
    );
}

#[test]
fn postgres_redundant_index_session_blockers_check_json_snapshot() {
    let earlier = rules_path(RULE, "fixture", "earlier-unparsed");
    let shared = |name| {
        let root = rules_path(RULE, "fixture", name);
        let config = root.join(".no-mistakes.yml");
        (name, root, config)
    };
    let discard = rules_path(RULE, "fixture", "discard-blocker");
    assert_saved_fixture(
        "postgres_redundant_index_session_blockers",
        &[
            ("shared", earlier.clone(), earlier.join(".no-mistakes.yml")),
            ("per_file", earlier.clone(), earlier.join("per-file.yml")),
            ("discard", discard.clone(), discard.join(".no-mistakes.yml")),
            shared("rollback-unparsed"),
            shared("rollback-opaque"),
        ],
    );
}
