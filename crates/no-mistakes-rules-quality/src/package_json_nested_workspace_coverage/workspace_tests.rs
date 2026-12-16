use super::normalize_entry;
#[test]
fn normalizes_workspace_entries_without_collapsing_unresolved_parent_segments() {
    assert_eq!(
        normalize_entry("../../ts-shared/deploy-environment"),
        "../../ts-shared/deploy-environment"
    );
    assert_eq!(
        normalize_entry("./../../ts-shared/unused/../deploy-environment"),
        "../../ts-shared/deploy-environment"
    );
    assert_eq!(
        normalize_entry(r"..\..\ts-shared\deploy-environment"),
        "../../ts-shared/deploy-environment"
    );
}

#[test]
fn preserves_wildcard_parent_traversal_that_cannot_be_normalized_lexically() {
    assert_eq!(
        normalize_entry("../packages/*/../utils"),
        "../packages/*/../utils"
    );
}
