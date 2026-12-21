use super::*;

fn traverse_dotnet_dependents(root: &Path, target: &str) -> BTreeSet<String> {
    use crate::codebase::dependencies::{collect_and_filter_entries, Direction, TraverseArgs};
    use clap::Parser;

    let args = TraverseArgs::try_parse_from([
        "dependents",
        "--root",
        root.to_str().unwrap(),
        "--relationship",
        "dotnet",
        target,
    ])
    .expect("valid traverse args");
    let mut timings = crate::codebase::timing::PhaseTimings::start();
    let result = collect_and_filter_entries(&args, Direction::Dependents, root, &mut timings)
        .expect("traversal should succeed");
    result
        .file_paths()
        .map(|path| {
            no_mistakes_invocation::RepoPath::slash_os_display(
                path.strip_prefix(root).unwrap_or(path),
            )
        })
        .collect()
}

#[test]
fn dotnet_directory_build_overrides_honor_explicit_paths_and_counter_fixtures() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/codebase-analysis/dotnet-directory-build-overrides/fixture"),
    );

    assert_eq!(
        traverse_dotnet_dependents(&root, "shared/Custom.targets"),
        BTreeSet::from([
            "apps/CustomTargets/CustomTargets.csproj".to_string(),
            "apps/CustomTargets/Program.cs".to_string(),
            "apps/DisabledAfterOverride/DisabledAfterOverride.csproj".to_string(),
            "apps/DisabledAfterOverride/Program.cs".to_string(),
            "apps/InheritedTargets/InheritedTargets.csproj".to_string(),
            "apps/InheritedTargets/Program.cs".to_string(),
        ])
    );
    assert_eq!(
        traverse_dotnet_dependents(&root, "shared/Base.targets"),
        BTreeSet::from([
            "apps/CustomTargets/CustomTargets.csproj".to_string(),
            "apps/CustomTargets/Program.cs".to_string(),
            "apps/DisabledAfterOverride/DisabledAfterOverride.csproj".to_string(),
            "apps/DisabledAfterOverride/Program.cs".to_string(),
            "apps/InheritedTargets/InheritedTargets.csproj".to_string(),
            "apps/InheritedTargets/Program.cs".to_string(),
            "shared/Custom.targets".to_string(),
        ])
    );
    assert_eq!(
        traverse_dotnet_dependents(&root, "shared/ThisDirBase.targets"),
        BTreeSet::from([
            "apps/CustomTargets/CustomTargets.csproj".to_string(),
            "apps/CustomTargets/Program.cs".to_string(),
            "apps/DisabledAfterOverride/DisabledAfterOverride.csproj".to_string(),
            "apps/DisabledAfterOverride/Program.cs".to_string(),
            "apps/InheritedTargets/InheritedTargets.csproj".to_string(),
            "apps/InheritedTargets/Program.cs".to_string(),
            "shared/Custom.targets".to_string(),
        ])
    );
    assert!(traverse_dotnet_dependents(&root, "shared/UnresolvedExpr.targets").is_empty());
    assert_eq!(
        traverse_dotnet_dependents(&root, "shared/Custom.props"),
        BTreeSet::from([
            "apps/CustomProps/CustomProps.csproj".to_string(),
            "apps/CustomProps/Program.cs".to_string(),
        ])
    );
    assert_eq!(
        traverse_dotnet_dependents(&root, "shared/Base.props"),
        BTreeSet::from([
            "apps/CustomProps/CustomProps.csproj".to_string(),
            "apps/CustomProps/Program.cs".to_string(),
            "shared/Custom.props".to_string(),
        ])
    );

    let root_targets = traverse_dotnet_dependents(&root, "Directory.Build.targets");
    assert!(root_targets.contains("apps/DefaultProject/DefaultProject.csproj"));
    assert!(root_targets.contains("apps/CustomProps/CustomProps.csproj"));
    assert!(root_targets.contains("apps/LateProps/LateProps.csproj"));
    for excluded in [
        "apps/ConditionalAfterOverride/ConditionalAfterOverride.csproj",
        "apps/CustomTargets/CustomTargets.csproj",
        "apps/DisabledAfterOverride/DisabledAfterOverride.csproj",
        "apps/InheritedTargets/InheritedTargets.csproj",
        "apps/OptedOut/OptedOut.csproj",
        "apps/MissingOverride/MissingOverride.csproj",
        "apps/DynamicOverride/DynamicOverride.csproj",
        "apps/SkippedAfterOverride/SkippedAfterOverride.csproj",
        "apps/Unconfigured/Unconfigured.csproj",
    ] {
        assert!(
            !root_targets.contains(excluded),
            "did not expect {excluded} under Directory.Build.targets: {root_targets:?}"
        );
    }

    let root_props = traverse_dotnet_dependents(&root, "Directory.Build.props");
    assert!(root_props.contains("apps/LateProps/LateProps.csproj"));
    assert!(root_props.contains("apps/DefaultProject/DefaultProject.csproj"));
    assert!(root_props.contains("apps/SkippedAfterOverride/SkippedAfterOverride.csproj"));
    assert!(!root_props.contains("apps/CustomProps/CustomProps.csproj"));
    assert!(traverse_dotnet_dependents(&root, "shared/Unused.targets").is_empty());
}

#[test]
fn dotnet_directory_build_override_works_without_directory_build_files() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/codebase-analysis/dotnet-directory-build-override-only/fixture"),
    );

    assert_eq!(
        traverse_dotnet_dependents(&root, "shared/Base.targets"),
        BTreeSet::from([
            "shared/Custom.targets".to_string(),
            "src/App/App.csproj".to_string(),
            "src/App/Program.cs".to_string(),
        ])
    );
}
