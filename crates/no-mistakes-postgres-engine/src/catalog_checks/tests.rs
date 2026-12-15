use super::*;

#[test]
fn shape_rules_ignore_gaps_in_categories_their_scan_never_consumes() {
    for (rule_id, category, expected) in [
        ("postgres-array-columns", Category::Indexes, false),
        ("postgres-array-columns", Category::Columns, true),
        ("postgres-array-columns", Category::Triggers, false),
        ("postgres-required-comments", Category::Constraints, false),
        ("postgres-object-naming", Category::Constraints, false),
        ("postgres-object-naming", Category::Indexes, true),
        ("postgres-table-shape", Category::Indexes, true),
        ("postgres-finite-text-columns", Category::Triggers, false),
    ] {
        assert_eq!(
            is_shape_rule(rule_id)
                && consumed_categories(rule_id, false, || comment_categories(true, false, false))
                    .contains(&category),
            expected,
            "{rule_id} {category:?}"
        );
    }
}
