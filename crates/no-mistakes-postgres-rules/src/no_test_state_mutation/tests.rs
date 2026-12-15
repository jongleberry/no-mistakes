use super::*;

#[test]
fn only_requested_database_mutations_match() {
    for kind in [
        "CREATE FUNCTION",
        "ALTER TYPE",
        "DROP MATERIALIZED VIEW",
        "ALTER SYSTEM",
        "TRUNCATE",
    ] {
        assert!(banned_kind(kind), "{kind}");
    }
    for kind in ["INSERT", "UPDATE", "COMMENT", "CREATE ROLE", "DROP POLICY"] {
        assert!(!banned_kind(kind), "{kind}");
    }
}
