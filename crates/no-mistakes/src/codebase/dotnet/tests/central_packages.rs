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
    assert_eq!(imported, vec![sibling.clone(), shared]);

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
    assert_eq!(above_same_dir, vec![sibling]);

    assert!(central_package_imports(
        &nested,
        r#"<Import Project="$(MSBuildThisFileDirectory)Packages.props" /><Import Project="Packages.props" Sdk="Microsoft.NET.Sdk" />"#,
        &visible_files,
        &ancestors,
    )
    .is_empty());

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
