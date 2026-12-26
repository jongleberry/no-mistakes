use super::effective_mode;

#[test]
fn defaults_match_typescript_6_module_kinds() {
    for (module, expected) in [
        (None, "bundler"),
        (Some("None"), "classic"),
        (Some("CommonJS"), "bundler"),
        (Some("AMD"), "classic"),
        (Some("UMD"), "classic"),
        (Some("System"), "classic"),
        (Some("ES2015"), "bundler"),
        (Some("ES2020"), "bundler"),
        (Some("ES2022"), "bundler"),
        (Some("ESNext"), "bundler"),
        (Some("Node16"), "node16"),
        (Some("Node18"), "node16"),
        (Some("Node20"), "node16"),
        (Some("NodeNext"), "nodenext"),
        (Some("Preserve"), "bundler"),
    ] {
        assert_eq!(effective_mode(module, None), expected, "{module:?}");
        assert_eq!(
            effective_mode(module, Some("node10")),
            "node10",
            "{module:?}"
        );
    }
}
