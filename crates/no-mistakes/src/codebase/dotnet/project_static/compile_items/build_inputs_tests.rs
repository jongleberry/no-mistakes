use super::super::super::review_tests::{parse_saved, saved_plan};
use super::is_build_input;
use crate::codebase::dotnet::{normalize_path, DotnetFactMap};

#[test]
fn build_input_discovery_keeps_unconfigured_test_owners() {
    use crate::codebase::ts_source::{FileInventory, SourceStore};

    let root = saved_plan("dotnet-input-owners");
    let files: Vec<_> = crate::codebase::ts_source::discover_visible_paths(&root)
        .into_iter()
        .map(|path| normalize_path(&path))
        .collect();
    let sources = SourceStore::new(std::sync::Arc::new(FileInventory::from_paths(&files)));
    for changed in ["shared.json", "Ui.Tests/App.xaml", "Ui.Tests/Custom.xaml"] {
        let mut facts = DotnetFactMap::default();
        facts.discover_copy_owners(&files, &[root.join(changed)], &sources, |file| {
            file.ends_with("UiTests.cs")
        });
        let owners = &facts.discovered_copy_owners;
        assert_eq!(owners.len(), 1, "{changed}");
        assert_eq!(
            owners[0].project_path,
            root.join("Ui.Tests/Ui.Tests.csproj")
        );
        assert!(!owners[0]
            .build_inputs
            .contains(&root.join("Ui.Tests/View.xaml")));
    }
}

#[test]
fn build_input_defaults_keep_distinct_xaml_memberships() {
    let root = saved_plan("dotnet-input-owners");
    for name in ["Pages", "Mobile"] {
        let dir = root.join(name);
        let facts = parse_saved(&root, &dir.join(format!("{name}.csproj")));
        assert!(
            facts.build_inputs.contains(&dir.join("View.xaml")),
            "{name}"
        );
        assert!(
            !facts.build_inputs.contains(&dir.join("App.xaml")),
            "{name}"
        );
    }
}

#[test]
fn recognizes_build_input_names_case_insensitively_without_matching_prefixes() {
    assert!(is_build_input("additionalfiles"));
    assert!(is_build_input("MAUIXAML"));
    assert!(!is_build_input("PageMetadata"));
}

#[test]
fn wpf_app_becomes_a_page_when_application_defaults_are_disabled() {
    let root = saved_plan("dotnet-input-owners");
    let facts = parse_saved(&root, &root.join("Wpf.Tests/Wpf.Tests.csproj"));
    assert!(facts
        .build_inputs
        .contains(&root.join("Wpf.Tests/App.xaml")));
}
