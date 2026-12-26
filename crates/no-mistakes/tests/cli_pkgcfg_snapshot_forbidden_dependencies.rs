use super::check_json_snapshot::{
    assert_saved_fixture_report, assert_saved_fixture_with_env, rules_path,
};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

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
    let cycle = rules_path("forbidden-dependencies", "fixture", "import-cycle");
    let cases = [
        ("basic", basic.clone(), cfg("basic.yml")),
        (
            "import_cycle",
            cycle.clone(),
            cycle.join(".no-mistakes.yml"),
        ),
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
            "callback_reads",
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/test-plan/test-body-resources"),
            cfg("callback-reads.yml"),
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
        (
            "import_forms_type_imports_explicit_true",
            rules_path(
                "forbidden-dependencies",
                "fixture",
                "import-forms-type-imports",
            ),
            cfg("import-forms-type-imports-true.yml"),
        ),
    ];
    let report =
        assert_saved_fixture_report("forbidden_dependencies", &cases, &[("PATH", "")], &[]);
    assert_reproduce_commands_resolve_targets_and_skip_supplemental(&cases, &report);
}

fn parse_single_quoted_cli(command: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut in_quotes = false;
    let mut chars = command.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '\'' {
                in_quotes = false;
            } else {
                current.push(ch);
            }
        } else if ch == '\'' {
            in_quotes = true;
            in_token = true;
        } else if ch == '\\' {
            if let Some(escaped) = chars.next() {
                current.push(escaped);
                in_token = true;
            }
        } else if ch.is_whitespace() {
            if in_token {
                args.push(std::mem::take(&mut current));
                in_token = false;
            }
        } else {
            current.push(ch);
            in_token = true;
        }
    }
    if in_token {
        args.push(current);
    }
    assert!(!in_quotes, "unterminated single quote in {command}");
    args
}

fn assert_reproduce_commands_resolve_targets_and_skip_supplemental(
    cases: &[(&str, PathBuf, PathBuf)],
    report: &Value,
) {
    let mut executed: BTreeSet<(PathBuf, String, String)> = BTreeSet::new();
    let mut supplemental_count = 0usize;
    for (label, root, _) in cases {
        let Some(findings) = report[label]["report"]["rules"].as_array() else {
            continue;
        };
        for finding in findings {
            if finding["rule"] != "forbidden-dependencies" {
                continue;
            }
            let Some(target) = finding["target"].as_str() else {
                continue;
            };
            let message = finding["message"].as_str().expect("finding message");
            let is_supplemental = target.starts_with("node:")
                || target == "missing/listener"
                || target.contains("/missing/");
            if is_supplemental {
                assert!(
                    !message.contains("Reproduce:"),
                    "{label}: supplemental finding for '{target}' must omit Reproduce: {message}"
                );
                supplemental_count += 1;
                continue;
            }
            let (_, repro) = message
                .split_once(" Reproduce: no-mistakes ")
                .unwrap_or_else(|| {
                    panic!("{label}: graph finding for '{target}' must print Reproduce: {message}")
                });
            if !executed.insert((root.clone(), repro.to_string(), target.to_string())) {
                continue;
            }
            run_reproduce_and_assert_target(label, root, repro, target);
        }
    }
    assert!(
        supplemental_count > 0,
        "expected supplemental findings without Reproduce"
    );
    assert!(
        !executed.is_empty(),
        "expected graph findings with Reproduce"
    );
}

fn run_reproduce_and_assert_target(label: &str, root: &Path, repro: &str, target: &str) {
    let args = parse_single_quoted_cli(repro);
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(root)
        .env("PATH", "")
        .args(["--lock-timeout", "0"])
        .args(&args)
        .output()
        .unwrap_or_else(|error| panic!("{label}: run Reproduce '{repro}': {error}"));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "{label}: Reproduce failed ({repro})\nstdout: {stdout}\nstderr: {stderr}"
    );
    let parsed: Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|error| panic!("{label}: invalid Reproduce JSON ({error}): {stdout}"));
    let files = parsed["files"]
        .as_array()
        .unwrap_or_else(|| panic!("{label}: missing files array in Reproduce output: {parsed}"));
    let matched = files.iter().any(|entry| {
        entry["module"].as_str() == Some(target)
            || entry["path"]
                .as_str()
                .is_some_and(|path| path.replace('\\', "/") == target)
    });
    assert!(
        matched,
        "{label}: Reproduce '{repro}' did not include target '{target}' in {parsed}"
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

#[test]
fn forbidden_dependencies_dart_visibility() {
    let report = crate::check_json_snapshot::assert_saved_fixture_report(
        "forbidden_dependencies_dart_visibility",
        &[crate::check_json_case::case(
            "stores",
            "test-cases/rules/forbidden-dependencies/dart-visibility",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
    let findings = report["stores"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["file"], "orders/lib/send.dart");
    assert_eq!(findings[0]["target"], "mailer/lib/store.dart");
}

#[test]
fn forbidden_dependencies_python_visibility() {
    let report = assert_saved_fixture_report(
        "forbidden_dependencies_python_visibility",
        &[crate::check_json_case::case(
            "shop",
            "test-cases/rules/forbidden-dependencies/python-visibility",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
    let findings = report["shop"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["file"], "shop/send.py");
    assert_eq!(findings[0]["target"], "shop/users.py");
}

#[test]
fn python_visibility_follows_only_the_imported_status() {
    let root = rules_path("forbidden-dependencies", "python-visibility", "");
    let paths = |direction: &str, file: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args([
                direction, file, "--depth", "1", "--format", "paths", "--root",
            ])
            .arg(&root)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap().replace('\r', "")
    };
    assert_eq!(
        paths("dependencies", "shadow.py"),
        "src/harbor/__init__.py\n"
    );
    assert_eq!(paths("dependencies", "shop/views.py"), "shop/orders.py\n");
    assert_eq!(paths("dependents", "shop/users.py"), "shop/send.py\n");
    assert_eq!(
        paths("dependents", "shop/orders.py"),
        "read.py\nshop/__init__.py\nshop/views.py\nstar.py\ntest_orders.py\n"
    );
    assert_eq!(
        paths("dependents", "src/harbor/flags.py"),
        "conditional.py\ndisplay.py\ndotted.py\nlocal.py\nreport.py\nsrc/harbor/__init__.py\n"
    );
}
