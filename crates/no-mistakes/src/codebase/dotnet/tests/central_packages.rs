use super::*;
use crate::fx::FxHashSet;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn visible(files: &BTreeSet<PathBuf>) -> FxHashSet<&Path> {
    files.iter().map(PathBuf::as_path).collect()
}

#[test]
fn central_package_imports_cover_unclosed_comments_msbuild_and_ancestors() {
    let nested = PathBuf::from("/repo/src/Directory.Packages.props");
    let parent = PathBuf::from("/repo/Directory.Packages.props");
    let sibling = PathBuf::from("/repo/src/Packages.props");
    let shared = PathBuf::from("/repo/shared/versions.props");
    let files = BTreeSet::from([
        nested.clone(),
        parent.clone(),
        sibling.clone(),
        shared.clone(),
    ]);
    let ancestors = BTreeSet::from([nested.clone(), parent.clone()]);
    let visible_files = visible(&files);

    assert!(
        central_package_imports(&nested, "<!-- unterminated", &visible_files, &ancestors)
            .contains(&parent),
        "unclosed comment should fall back to ancestor files"
    );
    assert!(
        central_package_imports(&shared, "<!-- unterminated", &visible_files, &ancestors)
            .is_empty(),
        "non-central file with unclosed comment should not fall back to central ancestors"
    );
    assert!(
        super::super::central_packages::central_ancestor_files(Path::new("/"), &files).is_empty()
    );

    let imported = central_package_imports(
        &nested,
        r#"<Import Project="Packages.props" /><Import Project="../shared/versions.props" /><Import Project="../shared/versions.props" />"#,
        &visible_files,
        &ancestors,
    );
    assert_eq!(imported, vec![sibling.clone(), shared.clone()]);

    let above = central_package_imports(
        &nested,
        r#"<Import Project="$([MSBuild]::GetPathOfFileAbove('Directory.Packages.props', '$(MSBuildThisFileDirectory)..'))" />"#,
        &visible_files,
        &ancestors,
    );
    assert_eq!(above, vec![parent.clone()]);

    let above_same_dir = central_package_imports(
        &nested,
        r#"<Import Project="$([MSBuild]::GetPathOfFileAbove('Packages.props'))" />"#,
        &visible_files,
        &ancestors,
    );
    assert_eq!(above_same_dir, vec![sibling.clone()]);

    let this_dir = central_package_imports(
        &nested,
        r#"<Import Project="$(MSBuildThisFileDirectory)Packages.props" /><Import Project="Packages.props" Sdk="Microsoft.NET.Sdk" />"#,
        &visible_files,
        &ancestors,
    );
    assert_eq!(this_dir, vec![sibling]);

    let this_dir_parent = central_package_imports(
        &nested,
        r#"<Import Project="$(msbuildthisfiledirectory)..\shared\versions.props" />"#,
        &visible_files,
        &ancestors,
    );
    assert_eq!(this_dir_parent, vec![shared]);

    for ignored in [
        r#"<Import Project="$(UnknownDir)Packages.props" />"#,
        r#"<Import Project="$(MSBuildProjectDirectory)Packages.props" />"#,
        r#"<Import Project="$(MSBuildThisFileDirectory)$(Dynamic).props" />"#,
        r#"<Import Project="$(MSBuildThisFileDirectory)Directory.Packages.props" />"#,
        r#"<Import Project="$(MSBuildThisFileDirectory)Missing.props" />"#,
        r#"<Import Project="$(MSBuildThisFileDirectory)Packages.props" Sdk="Microsoft.NET.Sdk" />"#,
    ] {
        assert!(
            central_package_imports(&nested, ignored, &visible_files, &ancestors).is_empty(),
            "expected empty for {ignored}"
        );
    }

    let commented = central_package_imports(
        &nested,
        r#"<!-- <Import Project="Packages.props" /> --><Import Project="..\Directory.Packages.props" />"#,
        &visible_files,
        &ancestors,
    );
    assert_eq!(commented, vec![parent.clone()]);

    let cdata = central_package_imports(
        &nested,
        r#"<![CDATA[<Import Project="Packages.props" />]]><Import Project="..\Directory.Packages.props" />"#,
        &visible_files,
        &ancestors,
    );
    assert_eq!(cdata, vec![parent]);
}

#[test]
fn dotnet_msbuild_imports_follow_non_ancestor_and_differently_named_chains() {
    use crate::codebase::dependencies::{collect_and_filter_entries, Direction, TraverseArgs};
    use clap::Parser;

    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/codebase-analysis/dotnet-msbuild-imports/fixture"),
    );
    let dependents_for = |target: &str| -> BTreeSet<String> {
        let args =
            TraverseArgs::try_parse_from(["dependents", "--root", root.to_str().unwrap(), target])
                .expect("valid traverse args");
        let mut timings = crate::codebase::timing::PhaseTimings::start();
        let result = collect_and_filter_entries(&args, Direction::Dependents, &root, &mut timings)
            .expect("dependents traversal should succeed");
        result
            .file_paths()
            .map(|p| {
                no_mistakes_invocation::RepoPath::slash_os_display(
                    p.strip_prefix(&root).unwrap_or(p),
                )
            })
            .collect()
    };

    assert_eq!(
        dependents_for("shared/base.props"),
        BTreeSet::from([
            "apps/WebApp/Directory.Packages.props".to_string(),
            "apps/WebApp/Program.cs".to_string(),
            "apps/WebApp/WebApp.csproj".to_string(),
            "shared/versions.props".to_string(),
        ])
    );
    assert_eq!(
        dependents_for("shared/common.targets"),
        BTreeSet::from([
            "apps/WebApp/Program.cs".to_string(),
            "apps/WebApp/WebApp.csproj".to_string(),
        ])
    );
    assert_eq!(
        dependents_for("shared/this-dir.props"),
        BTreeSet::from([
            "apps/WebApp/Directory.Packages.props".to_string(),
            "apps/WebApp/Program.cs".to_string(),
            "apps/WebApp/WebApp.csproj".to_string(),
            "shared/versions.props".to_string(),
        ])
    );
    assert!(dependents_for("shared/unresolved-expr.props").is_empty());
    assert_eq!(
        dependents_for("shared/build.props"),
        BTreeSet::from([
            "apps/WebApp/Directory.Build.props".to_string(),
            "apps/WebApp/Program.cs".to_string(),
            "apps/WebApp/WebApp.csproj".to_string(),
        ])
    );
    assert!(dependents_for("shared/disabled-build.props").is_empty());
    assert!(dependents_for("shared/unused.props").is_empty());
    assert!(dependents_for("apps/Unrelated/Sdk.props").is_empty());
}

#[test]
fn get_path_of_file_above_honors_start_directory_argument() {
    let current = PathBuf::from("/repo/apps/team/WebApp/Directory.Packages.props");
    let wrong_parent = PathBuf::from("/repo/apps/team/versions.props");
    let wrong_grandparent = PathBuf::from("/repo/apps/versions.props");
    let shared_target = PathBuf::from("/repo/shared/versions.props");
    let two_up = PathBuf::from("/repo/apps/multi.props");
    let one_up = PathBuf::from("/repo/apps/team/multi.props");
    let files = BTreeSet::from([
        current.clone(),
        wrong_parent.clone(),
        wrong_grandparent.clone(),
        shared_target.clone(),
        two_up.clone(),
        one_up.clone(),
    ]);
    let visible_files = visible(&files);
    let ancestors = BTreeSet::new();

    for expr in [
        r#"<Import Project="$([MSBuild]::GetPathOfFileAbove('versions.props', '$(MSBuildThisFileDirectory)../../../shared'))" />"#,
        r#"<Import Project='$([MSBuild]::GetPathOfFileAbove("versions.props", "$(MSBuildThisFileDirectory)/../../../shared"))' />"#,
        r#"<Import Project='$([msbuild]::getpathoffileabove("versions.props", "$(msbuildthisfiledirectory)..\..\..\shared"))' />"#,
    ] {
        assert_eq!(
            central_package_imports(&current, expr, &visible_files, &ancestors),
            vec![shared_target.clone()],
            "{expr}"
        );
    }

    assert_eq!(
        central_package_imports(
            &current,
            r#"<Import Project="$([MSBuild]::GetPathOfFileAbove('multi.props', '$(MSBuildThisFileDirectory)../..'))" />"#,
            &visible_files,
            &ancestors,
        ),
        vec![two_up]
    );

    assert_eq!(
        central_package_imports(
            &current,
            r#"<Import Project="$([MSBuild]::GetPathOfFileAbove(versions.props, ../../../shared))" />"#,
            &visible_files,
            &ancestors,
        ),
        vec![shared_target]
    );

    for invalid in [
        r#"<Import Project="$([MSBuild]::GetPathOfFileAbove('versions.props', '$(UnknownDir)/shared'))" />"#,
        r#"<Import Project="$([MSBuild]::GetPathOfFileAbove('versions.props', '$(MSBuildThisFileDirectory)..', 'extra'))" />"#,
        r#"<Import Project="$([MSBuild]::GetPathOfFileAbove('$(DynamicName)', '$(MSBuildThisFileDirectory)..'))" />"#,
        r#"<Import Project="$([MSBuild]::GetPathOfFileAbove('versions.props', '$(MSBuildThisFileDirectory)..')" />"#,
        r#"<Import Project="$([MSBuild]::GetPathOfFileAbove('versions.props', ''))" />"#,
        r#"<Import Project="$([MSBuild]::GetPathOfFileAbove('versions.props', '$(MSBuildThisFileDirectory)sub($(Var))'))" />"#,
        r#"<Import Project="$([MSBuild]::GetPathOfFileAbove('versions.props', a(b))" />"#,
    ] {
        assert!(
            central_package_imports(&current, invalid, &visible_files, &ancestors).is_empty(),
            "expected empty for {invalid}"
        );
    }
}

#[test]
fn dotnet_get_path_above_fixture_resolves_multi_level_and_sibling_roots() {
    use crate::codebase::dependencies::{collect_and_filter_entries, Direction, TraverseArgs};
    use clap::Parser;

    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/codebase-analysis/dotnet-get-path-above/fixture"),
    );
    let dependents_for = |target: &str| -> BTreeSet<String> {
        let args =
            TraverseArgs::try_parse_from(["dependents", "--root", root.to_str().unwrap(), target])
                .expect("valid traverse args");
        let mut timings = crate::codebase::timing::PhaseTimings::start();
        let result = collect_and_filter_entries(&args, Direction::Dependents, &root, &mut timings)
            .expect("dependents traversal should succeed");
        result
            .file_paths()
            .map(|p| {
                no_mistakes_invocation::RepoPath::slash_os_display(
                    p.strip_prefix(&root).unwrap_or(p),
                )
            })
            .collect()
    };

    assert_eq!(
        dependents_for("shared/versions.props"),
        BTreeSet::from([
            "apps/team/WebApp/Directory.Packages.props".to_string(),
            "apps/team/WebApp/Program.cs".to_string(),
            "apps/team/WebApp/WebApp.csproj".to_string(),
        ])
    );
    assert!(dependents_for("apps/versions.props").is_empty());
    assert_eq!(
        dependents_for("apps/multi.props"),
        BTreeSet::from([
            "apps/team/ApiApp/ApiApp.csproj".to_string(),
            "apps/team/ApiApp/Directory.Packages.props".to_string(),
            "apps/team/ApiApp/Program.cs".to_string(),
        ])
    );
    assert!(dependents_for("apps/team/multi.props").is_empty());
}
