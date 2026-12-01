use super::super::regions::{display_name, scan, Scan};
use std::path::Path;

pub(super) fn fixture(name: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/query-reached-per-item/language-region-bindings");
    std::fs::read_to_string(root.join(name)).unwrap()
}

fn assert_bindings(parsed: &Scan, expected: &[(&str, &str)]) {
    assert!(!parsed.unparseable);
    for (function, binding) in expected {
        assert!(
            parsed.shadows.iter().any(|(name, names)| {
                display_name(name) == *function && names.iter().any(|name| name == binding)
            }),
            "{function} is missing binding {binding}: {:?}",
            parsed.shadows
        );
    }
}

#[test]
fn rust_recognizes_import_groups_renames_and_nested_module_boundaries() {
    let parsed = scan(&fixture("import_bindings.rs"), "rs");
    assert_bindings(
        &parsed,
        &[
            ("check", "imported"),
            ("check", "second"),
            ("local", "fetch"),
            ("local", "*"),
        ],
    );
    assert!(parsed.shadows.iter().any(|(function, names)| {
        function.starts_with("check\0") && names.iter().any(|name| name == "*")
    }));
}

#[test]
fn python_recognizes_exception_patterns_and_scope_declarations() {
    let parsed = scan(&fixture("pattern_bindings.py"), "py");
    assert_bindings(
        &parsed,
        &[
            ("exception_binding", "fetch"),
            ("star_binding", "fetch"),
            ("mapping_binding", "fetch"),
            ("global_binding", "fetch"),
        ],
    );
    let nested = parsed
        .shadows
        .iter()
        .find(|(name, _)| display_name(name) == "nested")
        .unwrap();
    assert_eq!(
        nested
            .1
            .iter()
            .filter(|name| name.as_str() == "reload")
            .count(),
        2,
        "nonlocal declaration and enclosing assignment: {nested:?}"
    );
}
