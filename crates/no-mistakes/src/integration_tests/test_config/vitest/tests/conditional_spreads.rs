use super::*;

#[test]
fn conditional_spread_omits_key_rejects_reassigned_bindings_and_computed_values() {
    for value in ["reassigned", "computed-value"] {
        let file = format!("conditional-spread-{value}.config.mts");
        let (projects, _) = parse_with_unresolved(&fixture_dir("siblings"), &file);
        assert_eq!(projects.len(), 1);
        assert_ne!(projects[0].policy_name.as_deref(), Some("local"));
        assert_ne!(projects[0].include, vec!["backend/good.test.mts"]);
    }
}
