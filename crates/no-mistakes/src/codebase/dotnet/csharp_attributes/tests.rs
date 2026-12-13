use super::{candidates, collect_attribute_flags, AttributeFacts};

fn imports(path: &str) -> AttributeFacts {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/mixed-attributes");
    collect_attribute_flags(&std::fs::read_to_string(root.join(path)).unwrap()).imports
}

#[test]
fn each_spelling_uses_its_own_alias_and_namespace_lookup() {
    let shared = imports("shared/Imports.cs");
    for path in ["local/LocalLookup.cs", "shared/GlobalLookup.cs"] {
        let facts = imports(path);
        let globals = if path.starts_with("shared/") {
            &shared.globals[..]
        } else {
            &[]
        };
        let targets = candidates(&facts.methods[0], &facts.local, globals);
        assert!(targets.contains("System.String"), "{targets:?}");
        assert!(targets.contains("Xunit.FactAttribute"), "{targets:?}");
        assert!(!targets.contains("Fact"));
    }
    let helper = imports("shared/Helper.cs");
    let exact = candidates(&helper.methods[0], &helper.local, &shared.globals);
    assert_eq!(exact, ["System.String".to_owned()].into());
}
