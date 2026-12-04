use super::normalized_repository_action;

#[test]
fn normalizes_only_valid_remote_paths_and_keeps_the_ref() {
    assert_eq!(
        normalized_repository_action(r"/owner//repo\path/@tag/with/slashes").as_deref(),
        Some("owner/repo/path@tag/with/slashes")
    );
    for reference in [
        "owner/repo@tag",
        "owner//repo",
        "owner//repo@",
        "owner//repo@tag@extra",
        "//@tag",
        "/owner//@tag",
        "./owner//repo@tag",
        r".\owner\repo@tag",
        "$/owner//repo@tag",
        "docker://owner//repo@tag",
        "${{ inputs.owner }}//repo@tag",
    ] {
        assert_eq!(normalized_repository_action(reference), None, "{reference}");
    }
}
