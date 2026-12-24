use super::{candidates, collect_attribute_flags_from_tree, AttributeFacts, AttributeFlags};

fn collect_attribute_flags(source: &str) -> AttributeFlags {
    let (tree, conditional) = super::super::csharp_declarations::parse_csharp_tree(source);
    collect_attribute_flags_from_tree(&tree, source, &conditional)
}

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

#[test]
fn evaluated_symbols_exclude_inactive_global_aliases_without_guessing_static_symbols() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/conditional-membership/known");
    let project = super::super::project::parse_msbuild_json(
        &root.join("Known.csproj"),
        &std::fs::read_to_string(root.join("evaluated.json")).unwrap(),
    )
    .unwrap();
    let path = root.join("Aliases.cs");
    let imports = collect_attribute_flags(&std::fs::read_to_string(&path).unwrap()).imports;
    let active = |owner| {
        imports
            .globals
            .iter()
            .filter_map(|import| super::conditions::active(import, owner, &path))
            .map(|import| (import.alias.unwrap(), import.target, import.speculative))
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(
        active(Some(&project)),
        [
            ("Verify".into(), "System.ObsoleteAttribute".into(), false),
            ("Compatible".into(), "Xunit.FactAttribute".into(), true)
        ]
        .into()
    );
    assert_eq!(active(None).len(), 3);
}

#[test]
fn local_and_complex_conditions_do_not_hide_a_possible_test() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/conditional-guards");
    let evaluated = |file| {
        super::super::project::parse_msbuild_json(
            &root.join("Known.csproj"),
            &std::fs::read_to_string(root.join(file)).unwrap(),
        )
        .unwrap()
    };
    assert!(evaluated("multi.json").defines.is_none());
    let project = evaluated("evaluated.json");
    let active = |file| {
        let path = root.join(file);
        collect_attribute_flags(&std::fs::read_to_string(&path).unwrap())
            .imports
            .globals
            .iter()
            .filter_map(|import| super::conditions::active(import, Some(&project), &path))
            .map(|import| (import.target, import.speculative))
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(
        active("Guards.cs"),
        [
            ("System.ObsoleteAttribute".into(), false),
            ("Xunit.TheoryAttribute".into(), true),
        ]
        .into()
    );
    assert_eq!(
        active("Local.cs"),
        [("Xunit.FactAttribute".into(), true)].into()
    );
}
