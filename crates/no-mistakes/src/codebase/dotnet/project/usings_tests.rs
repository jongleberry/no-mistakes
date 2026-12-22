use super::*;

#[test]
fn evaluated_usings_and_import_flags_match_msbuild_semantics() {
    let payload = serde_json::json!({
        "Properties": {
            "ImportDirectoryBuildProps": "true",
            "ImportDirectoryBuildTargets": ""
        },
        "Items": {
            "Using": [
                { "Identity": "Core.Alpha" },
                { "identity": " Core.Beta " },
                { "Identity": "   " }
            ]
        }
    });
    let usings = evaluated_usings(payload.get("Items"));
    assert_eq!(
        usings,
        BTreeSet::from(["Core.Alpha".to_string(), "Core.Beta".to_string()])
    );

    let project_dir = Path::new("/repo/src/App");
    let mut facts = super::super::DotnetProjectFacts::default();
    apply_import_flags(payload.get("Properties"), project_dir, &mut facts);
    assert!(facts.import_directory_build_props);
    assert!(!facts.import_directory_build_targets);
    assert_eq!(facts.directory_build_props_path, DirectoryBuildPath::Auto);
    assert_eq!(facts.directory_build_targets_path, DirectoryBuildPath::Auto);

    let disabled = serde_json::json!({
        "ImportDirectoryBuildProps": "false",
        "ImportDirectoryBuildTargets": "TRUE",
        "DirectoryBuildPropsPath": "../../shared/Custom.props",
        "DirectoryBuildTargetsPath": "  shared\\Custom.targets  "
    });
    apply_import_flags(Some(&disabled), project_dir, &mut facts);
    assert!(!facts.import_directory_build_props);
    assert!(facts.import_directory_build_targets);
    assert_eq!(
        facts.directory_build_props_path,
        DirectoryBuildPath::Explicit(super::super::resolve_msbuild_path(
            project_dir,
            "../../shared/Custom.props"
        ))
    );
    assert_eq!(
        facts.directory_build_targets_path,
        DirectoryBuildPath::Explicit(super::super::resolve_msbuild_path(
            project_dir,
            "shared\\Custom.targets"
        ))
    );

    let cleared = serde_json::json!({
        "DirectoryBuildPropsPath": "   ",
        "DirectoryBuildTargetsPath": ""
    });
    apply_import_flags(Some(&cleared), project_dir, &mut facts);
    assert_eq!(facts.directory_build_props_path, DirectoryBuildPath::Auto);
    assert_eq!(facts.directory_build_targets_path, DirectoryBuildPath::Auto);

    let late_props = serde_json::json!({
        "DirectoryBuildPropsPath": "../../shared/Custom.props",
        "_DirectoryBuildPropsBasePath": "/repo",
        "_DirectoryBuildPropsFile": "Directory.Build.props"
    });
    apply_import_flags(Some(&late_props), project_dir, &mut facts);
    assert_eq!(
        facts.directory_build_props_path,
        DirectoryBuildPath::Explicit(super::super::resolve_msbuild_path(
            Path::new("/repo"),
            "Directory.Build.props"
        ))
    );

    let no_ancestor = serde_json::json!({
        "DirectoryBuildPropsPath": "../../shared/Custom.props",
        "_DirectoryBuildPropsBasePath": "",
        "_DirectoryBuildPropsFile": "Directory.Build.props"
    });
    apply_import_flags(Some(&no_ancestor), project_dir, &mut facts);
    assert_eq!(facts.directory_build_props_path, DirectoryBuildPath::Auto);

    let with_globals = serde_json::json!({
        "PackageReference": [{ "Identity": "Ordinary.Pkg" }],
        "GlobalPackageReference": [{ "Identity": "Global.Pkg" }]
    });
    let enabled_props = serde_json::json!({ "ManagePackageVersionsCentrally": "true" });
    let disabled_props = serde_json::json!({ "ManagePackageVersionsCentrally": "false" });
    let unset_props = serde_json::json!({ "ManagePackageVersionsCentrally": "" });
    assert_eq!(
        evaluated_package_references(Some(&enabled_props), Some(&with_globals)),
        BTreeSet::from(["Global.Pkg".to_string(), "Ordinary.Pkg".to_string()])
    );
    assert_eq!(
        evaluated_package_references(Some(&disabled_props), Some(&with_globals)),
        BTreeSet::from(["Ordinary.Pkg".to_string()])
    );
    assert_eq!(
        evaluated_package_references(Some(&unset_props), Some(&with_globals)),
        BTreeSet::from(["Ordinary.Pkg".to_string()])
    );
    assert_eq!(
        evaluated_package_references(None, Some(&with_globals)),
        BTreeSet::from(["Ordinary.Pkg".to_string()])
    );

    let cmd = super::super::msbuild_command(&project_dir.join("App.csproj"), "dotnet");
    assert!(cmd
        .get_envs()
        .any(|(key, setting)| key == "MSBUILDNOINPROCNODE" && setting.is_none()));
    for flag in ["-nodeReuse:false", "-maxCpuCount:1", "-noLogo"] {
        assert!(cmd.get_args().any(|arg| arg == flag));
    }
    for (name, value) in [
        ("MSBUILDDISABLENODEREUSE", "1"),
        ("DOTNET_CLI_USE_MSBUILD_SERVER", "0"),
        ("MSBUILDUSESERVER", "0"),
        ("DOTNET_CLI_RUN_MSBUILD_OUTOFPROC", "0"),
        ("DOTNET_CLI_USE_MSBUILDNOINPROCNODE", "0"),
        ("DOTNET_NOLOGO", "1"),
        ("DOTNET_CLI_TELEMETRY_OPTOUT", "1"),
        ("DOTNET_GENERATE_ASPNET_CERTIFICATE", "false"),
        ("DOTNET_CLI_WORKLOAD_UPDATE_NOTIFY_DISABLE", "true"),
    ] {
        assert!(cmd
            .get_envs()
            .any(|(key, setting)| key == name && setting == Some(value.as_ref())));
    }
    assert!(cmd.get_args().any(|arg| {
        let s = arg.to_string_lossy();
        s.contains("ManagePackageVersionsCentrally")
            && s.contains("DirectoryBuildPropsPath")
            && s.contains("DirectoryBuildTargetsPath")
            && s.contains("_DirectoryBuildPropsBasePath")
            && s.contains("_DirectoryBuildPropsFile")
            && s.contains("_DirectoryBuildTargetsBasePath")
            && s.contains("_DirectoryBuildTargetsFile")
    }));
}

#[test]
fn evaluated_friends_read_internals_visible_to_identities() {
    let payload = serde_json::json!({
        "Items": {
            "InternalsVisibleTo": [
                { "Identity": " Lib.Tests " },
                { "identity": "Lib.Other" },
                { "Identity": "" }
            ]
        }
    });
    let friends = evaluated_friends(payload.get("Items"));
    assert_eq!(
        friends,
        BTreeSet::from(["Lib.Tests".to_owned(), "Lib.Other".to_owned()])
    );
    assert!(evaluated_friends(None).is_empty());
    let cmd = super::super::msbuild_command(std::path::Path::new("/p/App.csproj"), "dotnet");
    assert!(cmd
        .get_args()
        .any(|arg| arg.to_string_lossy().contains("InternalsVisibleTo")));
}
