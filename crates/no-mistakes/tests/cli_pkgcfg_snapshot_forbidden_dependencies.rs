use super::check_json_snapshot::{assert_saved_fixture_with_env, rules_path};
use std::path::PathBuf;

fn cfg(name: &str) -> PathBuf {
    rules_path("forbidden-dependencies", "configs", name)
}

fn analysis_root(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
}

#[test]
fn forbidden_dependencies_json_matches_snapshot() {
    let basic = analysis_root("forbidden-dependencies-basic");
    let globs = analysis_root("forbidden-dependencies-globs");
    let suppression = rules_path("forbidden-dependencies", "fixture", "suppression");
    // Both jobs compare project facts. Keep SDK startup out of these parallel snapshots.
    assert_saved_fixture_with_env(
        "forbidden_dependencies",
        &[
            ("basic", basic.clone(), cfg("basic.yml")),
            (
                "suppression",
                suppression.clone(),
                suppression.join(".no-mistakes.yml"),
            ),
            (
                "invalid_suppressed_glob",
                suppression,
                cfg("invalid-suppressed-glob.yml"),
            ),
            (
                "directory_root",
                basic.clone(),
                cfg("basic-directory-root.yml"),
            ),
            (
                "relationships_all",
                basic.clone(),
                cfg("relationships-all.yml"),
            ),
            ("exclude_root", basic.clone(), cfg("exclude-root.yml")),
            ("file_exceptions", basic, cfg("file-exceptions.yml")),
            (
                "passes",
                analysis_root("forbidden-dependencies-passes"),
                cfg("passes.yml"),
            ),
            (
                "glob_module",
                analysis_root("forbidden-dependencies-glob-module"),
                cfg("glob-module.yml"),
            ),
            (
                "forbidden_file",
                analysis_root("forbidden-dependencies-file"),
                cfg("forbidden-file.yml"),
            ),
            (
                "import_type",
                analysis_root("forbidden-dependencies-relationships"),
                cfg("relationships.yml"),
            ),
            (
                "import_workspace",
                analysis_root("forbidden-dependencies-import-workspace"),
                cfg("import-workspace.yml"),
            ),
            (
                "multiple_applications",
                analysis_root("forbidden-dependencies-multi"),
                cfg("multi.yml"),
            ),
            (
                "directory_roots",
                analysis_root("forbidden-dependencies-directory"),
                cfg("directory.yml"),
            ),
            (
                "exceptions_union",
                globs.clone(),
                cfg("exceptions-union.yml"),
            ),
            ("bracket_globs", globs, cfg("bracket-globs.yml")),
            (
                "literal_directory_glob",
                analysis_root("forbidden-dependencies-globs").join("[literal"),
                cfg("literal-glob-root.yml"),
            ),
            (
                "uncalled_closure",
                analysis_root("forbidden-dependencies-uncalled-closure"),
                analysis_root("forbidden-dependencies-uncalled-closure").join(".no-mistakes.yml"),
            ),
            (
                "dotnet_nuget",
                rules_path("forbidden-dependencies", "fixture", "dotnet-nuget"),
                rules_path("forbidden-dependencies", "fixture", "dotnet-nuget")
                    .join(".no-mistakes.yml"),
            ),
            (
                "dotnet_nuget_passes",
                rules_path("forbidden-dependencies", "fixture", "dotnet-nuget-passes"),
                rules_path("forbidden-dependencies", "fixture", "dotnet-nuget-passes")
                    .join(".no-mistakes.yml"),
            ),
            (
                "dotnet_nuget_case_insensitive",
                rules_path(
                    "forbidden-dependencies",
                    "fixture",
                    "dotnet-nuget-case-insensitive",
                ),
                rules_path(
                    "forbidden-dependencies",
                    "fixture",
                    "dotnet-nuget-case-insensitive",
                )
                .join(".no-mistakes.yml"),
            ),
            (
                "dotnet_nuget_case_insensitive_glob",
                rules_path(
                    "forbidden-dependencies",
                    "fixture",
                    "dotnet-nuget-case-insensitive-glob",
                ),
                rules_path(
                    "forbidden-dependencies",
                    "fixture",
                    "dotnet-nuget-case-insensitive-glob",
                )
                .join(".no-mistakes.yml"),
            ),
            (
                "ts_module_case_sensitive_control",
                rules_path(
                    "forbidden-dependencies",
                    "fixture",
                    "ts-module-case-sensitive-control",
                ),
                rules_path(
                    "forbidden-dependencies",
                    "fixture",
                    "ts-module-case-sensitive-control",
                )
                .join(".no-mistakes.yml"),
            ),
            (
                "dotnet_slnx_malformed",
                rules_path("forbidden-dependencies", "fixture", "dotnet-slnx-malformed"),
                rules_path("forbidden-dependencies", "fixture", "dotnet-slnx-malformed")
                    .join(".no-mistakes.yml"),
            ),
            (
                "dotnet_slnx_empty",
                rules_path("forbidden-dependencies", "fixture", "dotnet-slnx-empty"),
                rules_path("forbidden-dependencies", "fixture", "dotnet-slnx-empty")
                    .join(".no-mistakes.yml"),
            ),
            (
                "import_forms_default",
                rules_path("forbidden-dependencies", "fixture", "import-forms-default"),
                rules_path("forbidden-dependencies", "fixture", "import-forms-default")
                    .join(".no-mistakes.yml"),
            ),
            (
                "import_forms_type_imports",
                rules_path(
                    "forbidden-dependencies",
                    "fixture",
                    "import-forms-type-imports",
                ),
                rules_path(
                    "forbidden-dependencies",
                    "fixture",
                    "import-forms-type-imports",
                )
                .join(".no-mistakes.yml"),
            ),
        ],
        &[("PATH", "")],
    );
}

#[test]
fn forbidden_dependencies_dotnet_static_fallback_json_matches_snapshot() {
    let fixture = |name| rules_path("forbidden-dependencies", "fixture", name);
    assert_saved_fixture_with_env(
        "forbidden_dependencies_dotnet_static_fallback",
        &[
            (
                "directory_build_props",
                fixture("dotnet-nuget-directory-build-props"),
                fixture("dotnet-nuget-directory-build-props").join(".no-mistakes.yml"),
            ),
            (
                "directory_packages_props",
                fixture("dotnet-nuget-directory-packages-props"),
                fixture("dotnet-nuget-directory-packages-props").join(".no-mistakes.yml"),
            ),
            (
                "package_version_only",
                fixture("dotnet-nuget-package-version-only"),
                fixture("dotnet-nuget-package-version-only").join(".no-mistakes.yml"),
            ),
            (
                "packages_props_disabled",
                fixture("dotnet-nuget-packages-props-disabled"),
                fixture("dotnet-nuget-packages-props-disabled").join(".no-mistakes.yml"),
            ),
            (
                "unresolved_property",
                fixture("dotnet-nuget-unresolved-property"),
                fixture("dotnet-nuget-unresolved-property").join(".no-mistakes.yml"),
            ),
            (
                "unresolvable_import",
                fixture("dotnet-nuget-unresolvable-import"),
                fixture("dotnet-nuget-unresolvable-import").join(".no-mistakes.yml"),
            ),
            (
                "reassigned_import_property",
                fixture("dotnet-nuget-reassigned-import-property"),
                fixture("dotnet-nuget-reassigned-import-property").join(".no-mistakes.yml"),
            ),
            (
                "reassigned_get_path_above",
                fixture("dotnet-nuget-reassigned-get-path-above"),
                fixture("dotnet-nuget-reassigned-get-path-above").join(".no-mistakes.yml"),
            ),
            (
                "explicit_sdk_import",
                fixture("dotnet-nuget-explicit-sdk-import"),
                fixture("dotnet-nuget-explicit-sdk-import").join(".no-mistakes.yml"),
            ),
            (
                "separate_global_remove",
                fixture("dotnet-nuget-separate-global-remove"),
                fixture("dotnet-nuget-separate-global-remove").join(".no-mistakes.yml"),
            ),
            (
                "unrelated_broken_project",
                fixture("dotnet-nuget-unrelated-broken-project"),
                fixture("dotnet-nuget-unrelated-broken-project").join(".no-mistakes.yml"),
            ),
            (
                "reached_via_route",
                fixture("dotnet-nuget-reached-via-route"),
                fixture("dotnet-nuget-reached-via-route").join(".no-mistakes.yml"),
            ),
            (
                "conditional_missing_import",
                fixture("dotnet-nuget-conditional-missing-import"),
                fixture("dotnet-nuget-conditional-missing-import").join(".no-mistakes.yml"),
            ),
            (
                "guarded_missing_import",
                fixture("dotnet-nuget-guarded-missing-import"),
                fixture("dotnet-nuget-guarded-missing-import").join(".no-mistakes.yml"),
            ),
            (
                "case_mismatched_guard",
                fixture("dotnet-nuget-case-mismatched-guard"),
                fixture("dotnet-nuget-case-mismatched-guard").join(".no-mistakes.yml"),
            ),
            (
                "literal_getpath_filename",
                fixture("dotnet-nuget-literal-getpath-filename"),
                fixture("dotnet-nuget-literal-getpath-filename").join(".no-mistakes.yml"),
            ),
            (
                "non_ascii_condition",
                fixture("dotnet-nuget-non-ascii-condition"),
                fixture("dotnet-nuget-non-ascii-condition").join(".no-mistakes.yml"),
            ),
        ],
        &[("PATH", "")],
    );
}
