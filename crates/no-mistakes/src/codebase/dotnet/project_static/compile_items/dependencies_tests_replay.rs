use super::{parse_saved, saved_deps_fixture};
use crate::codebase::dotnet::normalize_path;
use std::collections::BTreeSet;
use std::path::PathBuf;

#[test]
fn static_fallback_replays_property_pass_import_targets_for_reassigned_properties() {
    for name in [
        "dotnet-nuget-reassigned-import-property",
        "dotnet-nuget-reassigned-get-path-above",
    ] {
        let root = normalize_path(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../test-cases/rules/forbidden-dependencies/fixture")
                .join(name),
        );
        let facts = parse_saved(&root, &root.join("src/App/App.csproj"));
        assert_eq!(
            facts.package_references,
            BTreeSet::from(["Legacy.Json".to_string()]),
            "{name}"
        );
        assert!(facts.skipped_imports.is_empty(), "{name}");
    }
}

#[test]
fn static_fallback_reports_explicit_custom_sdk_import_as_skipped() {
    let root = normalize_path(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/forbidden-dependencies/fixture/dotnet-nuget-explicit-sdk-import",
    ));
    let facts = parse_saved(&root, &root.join("src/App/App.csproj"));
    assert!(facts.skipped_imports.iter().any(|msg| {
        msg.contains("dependencies.targets")
            && msg.contains("Custom.Sdk")
            && msg.contains("cannot be inspected statically")
    }));
}

#[test]
fn collect_dotnet_facts_builds_inventory_index_once_across_projects() {
    use crate::codebase::dotnet::{collect_dotnet_facts, inventory_counter, DotnetConfigProject};
    let root = saved_deps_fixture();
    let files: Vec<_> = crate::codebase::ts_source::discover_visible_paths(&root)
        .into_iter()
        .map(|path| normalize_path(&path))
        .collect();
    let projects = vec![
        DotnetConfigProject {
            name: "web".to_string(),
            project: "apps/team/WebApp/WebApp.csproj".to_string(),
            include: Vec::new(),
            exclude: Vec::new(),
            test: false,
        },
        DotnetConfigProject {
            name: "opt-out".to_string(),
            project: "apps/team/OptOutApp/OptOutApp.csproj".to_string(),
            include: Vec::new(),
            exclude: Vec::new(),
            test: false,
        },
    ];
    inventory_counter::begin(&root);
    let facts = collect_dotnet_facts(&root, &files, &projects);
    let build_count = inventory_counter::finish(&root);
    assert_eq!(facts.projects.len(), 2);
    assert_eq!(build_count, 1);
}
