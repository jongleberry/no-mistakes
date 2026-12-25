use super::check_json_snapshot::{assert_saved_fixture, rules_path};

pub(super) const RULE: &str = no_mistakes::codebase::rules::postgres_redundant_index::RULE_ID;

// A `DROP TABLE` in the same file removes a constraint's covering index only
// when it is written after the create: findings appear in 0001 (UNIQUE table
// constraint), 0003 (ALTER TABLE ADD CONSTRAINT UNIQUE) and 0005 (PRIMARY KEY
// table constraint), while 0002 (inline PRIMARY KEY) and 0004 (ALTER TABLE ADD
// CONSTRAINT PRIMARY KEY) drop their tables after the create and stay silent.
// 0006 proves that silence is the drop's doing and not the table's absence:
// the rebuilt table lives on without the constraint, so a surviving covering
// index would wrongly flag its plain index. 0007-0009 replay the same shape
// with the drop in a later file than the create it retires.
#[test]
fn postgres_redundant_index_same_file_check_json_snapshot() {
    assert_eq!(RULE, "postgres-redundant-index");
    assert_saved_fixture(
        "postgres_redundant_index_same_file",
        &[(
            "same_file_drop_before_create_keeps_constraint_index",
            rules_path(RULE, "fixture", "same-file-rebuild"),
            rules_path(RULE, "configs", "same-file-rebuild.yml"),
        )],
    );
}
