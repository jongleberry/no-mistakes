use super::*;
use std::path::PathBuf;

#[test]
fn csharp_namespaces_extracts_multiple_nested_and_global_usings() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/dotnet-graph-gaps/fixture"),
    );
    let source = std::fs::read_to_string(root.join("src/Core/MultiNamespace.cs")).unwrap();
    let (tree, _) = super::super::csharp_declarations::parse_csharp_tree(&source);
    let facts = extract(&tree, &source);
    assert_eq!(
        facts.namespaces,
        vec!["Core.Alpha".to_string(), "Core.Beta".to_string()]
    );
    assert!(!facts.usings.iter().any(|u| u.contains("FakeUsing")));

    let nested_source = "namespace Outer { namespace @Inner { using global::System.Linq; } }";
    let (nested_tree, _) = super::super::csharp_declarations::parse_csharp_tree(nested_source);
    let nested = extract(&nested_tree, nested_source);
    assert_eq!(
        nested.namespaces,
        vec!["Outer".to_string(), "Outer.Inner".to_string()]
    );
    assert_eq!(nested.usings, vec!["System.Linq".to_string()]);
    assert!(nested.global_usings.is_empty());

    let global_src = std::fs::read_to_string(root.join("src/App/GlobalUsings.cs")).unwrap();
    let (global_tree, _) = super::super::csharp_declarations::parse_csharp_tree(&global_src);
    let global_facts = extract(&global_tree, &global_src);
    assert_eq!(global_facts.global_usings, vec!["Core.Alpha".to_string()]);
    assert_eq!(global_facts.usings, vec!["Core.Alpha".to_string()]);
}
