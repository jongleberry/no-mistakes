// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{cargo_workspace_fixture, plan_cargo_in, selected_files};

#[test]
fn uncertainty_widens_only_reachable_owned_crates() {
    let root = cargo_workspace_fixture().with_file_name("uncertainty-owned");
    for key in ["macro", "read", "include", "invoke", "parse"] {
        let changed = match key {
            "macro" => format!("upstream_{key}/src/macro_def.rs"),
            "parse" => format!("upstream_{key}/src/parse_failure.rs"),
            _ => format!("app_{key}/tests/a.rs"),
        };
        let plan = plan_cargo_in(&root, &["--changed-file", &changed]);
        assert_eq!(plan["fallback_triggered"], true, "{key}: {plan:#}");
        let selection = serde_json::json!({
            "reason": plan["fallback_reason"],
            "files": selected_files(&plan),
        });
        insta::assert_snapshot!(
            format!("owned-{key}"),
            serde_json::to_string_pretty(&selection).unwrap()
        );
    }
}

#[test]
fn unchanged_uncertainty_in_an_unrelated_crate_does_not_widen_the_plan() {
    let root = cargo_workspace_fixture().with_file_name("uncertainty-unrelated");
    let plan = plan_cargo_in(
        &root,
        &["--changed-file", "app/tests/a.rs", "--config", "all.yml"],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
    assert_eq!(selected_files(&plan), ["app/tests/a.rs"], "{plan:#}");
}

#[test]
fn upstream_uncertainty_widens_only_configured_dependents() {
    let root = cargo_workspace_fixture().with_file_name("reader-scope");
    let plan = plan_cargo_in(
        &root,
        &[
            "--changed-file",
            "client/tests/a.rs",
            "--config",
            "dependent.yml",
        ],
    );
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(selected_files(&plan), ["client/tests/a.rs"], "{plan:#}");
    assert!(
        plan["fallback_reason"]
            .as_str()
            .unwrap()
            .contains("`tool/src/lib.rs` has an unresolved fixture read at line 1"),
        "{plan:#}"
    );
}

#[test]
fn dependent_uncertainty_widens_when_a_dependency_changes() {
    let root = cargo_workspace_fixture().with_file_name("uncertainty-dependent");
    let cases: [(&str, &str, &str, &[&str]); 6] = [
        (
            "macro-hides-call",
            "macro_app/tests/m.rs",
            "macro-hides-call.yml",
            &[
                "core/tests/price.rs",
                "macro_app/tests/m.rs",
                "macro_app/tests/plain.rs",
                "nested_macro/tests/n.rs",
            ],
        ),
        (
            "lib-macro-hides-call",
            "lib_macro_app/src/lib.rs",
            "lib-macro-hides-call.yml",
            &["core/tests/price.rs", "lib_macro_app/tests/plain.rs"],
        ),
        (
            "external-macro",
            "external_macro_app/tests/m.rs",
            "external-macro.yml",
            &[
                "core/tests/price.rs",
                "external_macro_app/tests/m.rs",
                "external_macro_app/tests/plain.rs",
            ],
        ),
        (
            "include-computed",
            "include_app/tests/m.rs",
            "include-computed.yml",
            &[
                "core/tests/price.rs",
                "include_app/tests/m.rs",
                "include_app/tests/plain.rs",
            ],
        ),
        (
            "reads-core-source",
            "read_source_app/tests/m.rs",
            "reads-core-source.yml",
            &[
                "core/tests/price.rs",
                "read_source_app/tests/m.rs",
                "read_source_app/tests/plain.rs",
            ],
        ),
        (
            "reads-core-literal",
            "read_literal_app/tests/m.rs",
            "reads-core-literal.yml",
            &[
                "core/tests/price.rs",
                "read_literal_app/tests/m.rs",
                "read_literal_app/tests/plain.rs",
            ],
        ),
    ];
    for (name, uncertain, config, expected) in cases {
        let plan = plan_cargo_in(
            &root,
            &[
                "--changed-file",
                "core/src/price.rs",
                "--config",
                config,
            ],
        );
        assert_eq!(plan["fallback_triggered"], true, "{name}: {plan:#}");
        let reason = plan["fallback_reason"].as_str().unwrap();
        assert!(
            reason.contains(&format!("`{uncertain}`")),
            "{name}: {reason}"
        );
        let mut files = selected_files(&plan);
        files.sort_unstable();
        assert_eq!(files, expected, "{name}: {plan:#}");
        assert!(
            !files.iter().any(|file| file.starts_with("other/")),
            "{name}: unrelated crate selected in {files:?}"
        );
    }
}

#[test]
fn unchanged_unowned_uncertainty_does_not_widen_another_change() {
    let root = cargo_workspace_fixture().with_file_name("uncertainty-unowned");
    let plan = plan_cargo_in(&root, &["--changed-file", "app/tests/a.rs"]);
    assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
    assert_eq!(selected_files(&plan), ["app/tests/a.rs"], "{plan:#}");
}

#[test]
fn changed_unowned_uncertainty_selects_the_configured_suite_with_lines() {
    let root = cargo_workspace_fixture().with_file_name("uncertainty-unowned");
    for (key, file) in [
        ("macro", "loose/macro_def.rs"),
        ("read", "loose/fixture_read.rs"),
        ("include", "loose/include.rs"),
        ("invoke", "loose/test_macro.rs"),
        ("parse", "loose/parse_failure.rs"),
    ] {
        let plan = plan_cargo_in(&root, &["--changed-file", file]);
        assert_eq!(plan["fallback_triggered"], true, "{key}: {plan:#}");
        assert_eq!(
            selected_files(&plan),
            ["app/tests/a.rs", "app/tests/b.rs"],
            "{key}: {plan:#}"
        );
        let reason = plan["fallback_reason"].as_str().unwrap();
        assert!(reason.contains("at line 3"), "{key}: {reason}");
        assert!(
            reason.contains("no owning Cargo package is known"),
            "{key}: {reason}"
        );
        insta::assert_snapshot!(format!("unowned-{key}"), reason);
    }
}

#[test]
fn judgeable_upstream_code_does_not_widen_the_plan() {
    let root = cargo_workspace_fixture().with_file_name("uncertainty-clean");
    let plan = plan_cargo_in(&root, &["--changed-file", "app/tests/a.rs"]);
    assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
    assert_eq!(selected_files(&plan), ["app/tests/a.rs"], "{plan:#}");
}

#[test]
fn workspace_metadata_reaches_a_configured_member_when_the_root_package_is_unselected() {
    let root = cargo_workspace_fixture().with_file_name("workspace-root-unselected");
    for changed in ["Cargo.toml", "Cargo.lock"] {
        let plan = plan_cargo_in(&root, &["--changed-file", changed]);
        assert_eq!(plan["fallback_triggered"], true, "{changed}: {plan:#}");
        assert_eq!(
            selected_files(&plan),
            ["app/tests/a.rs", "app/tests/b.rs"],
            "{changed}: {plan:#}"
        );
        assert!(
            plan["fallback_reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("affects Cargo workspace dependencies")),
            "{changed}: {plan:#}"
        );
    }
}

#[test]
fn patch_only_dependency_selects_configured_dependents() {
    let root = cargo_workspace_fixture().with_file_name("patched-reader");
    let plan = plan_cargo_in(&root, &["--changed-file", "tool/src/lib.rs"]);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(
        selected_files(&plan),
        ["app/tests/a.rs", "app/tests/b.rs"],
        "{plan:#}"
    );
    assert_eq!(
        plan["fallback_reason"].as_str().unwrap(),
        "`tool/src/lib.rs` has an unresolved fixture read at line 1",
        "{plan:#}"
    );
}

#[test]
fn transitive_path_patch_preserves_dependent_fallback() {
    let root = cargo_workspace_fixture().with_file_name("patch-transitive");
    let plan = plan_cargo_in(&root, &["--changed-file", "app/tests/a.rs"]);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(
        selected_files(&plan),
        ["app/tests/a.rs", "app/tests/b.rs"],
        "{plan:#}"
    );
    assert!(
        plan["fallback_reason"].as_str().is_some_and(|reason| {
            reason.contains("`vendor/bar/src/lib.rs` has an unresolved fixture read")
                && reason.contains("Cargo dependency overrides make crate reachability uncertain")
        }),
        "{plan:#}"
    );
}

#[test]
fn non_rust_changes_explain_unreachable_uncertainty_retained_for_safety() {
    let root = cargo_workspace_fixture().with_file_name("patched-reader");
    let plan = plan_cargo_in(&root, &["--changed-file", "input.txt"]);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    let reason = plan["fallback_reason"].as_str().unwrap();
    assert!(
        reason.contains("has an unresolved fixture read at line 1"),
        "{reason}"
    );
    assert!(
        reason.contains("changed file was not an owned Rust source"),
        "{reason}"
    );
}

#[test]
fn dependency_overrides_explain_unreachable_uncertainty_retained_for_safety() {
    let root = cargo_workspace_fixture().with_file_name("member-config-patch");
    let plan = plan_cargo_in(&root, &["--changed-file", "app/tests/a.rs"]);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(
        selected_files(&plan),
        ["app/tests/a.rs", "app/tests/b.rs"],
        "{plan:#}"
    );
    let reason = plan["fallback_reason"].as_str().unwrap();
    assert!(
        reason.contains("Cargo dependency overrides make crate reachability uncertain"),
        "{reason}"
    );
}
