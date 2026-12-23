// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{cargo_workspace_fixture, plan_cargo_in, selected_files};
use std::path::PathBuf;

#[test]
fn owned_uncertainty_widens_by_what_it_can_read() {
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
fn unreadable_reads_in_an_unrelated_crate_keep_the_wide_result() {
    let root = cargo_workspace_fixture().with_file_name("uncertainty-unrelated");
    let plan = plan_cargo_in(
        &root,
        &["--changed-file", "app/tests/a.rs", "--config", "all.yml"],
    );
    assert_eq!(
        selected_files(&plan),
        ["app/tests/a.rs", "unrelated/tests/u.rs"],
        "{plan:#}"
    );
    assert!(
        plan["fallback_reason"].as_str().is_some_and(|reason| {
            reason.contains("`unrelated/src/fixture_read.rs` has an unresolved fixture read at line 1")
        }),
        "{plan:#}"
    );
}

#[test]
fn unresolved_reads_in_an_unconfigured_crate_keep_the_configured_suite() {
    let root = cargo_workspace_fixture().with_file_name("reader-scope");
    for changed in ["client/tests/a.rs", "app/tests/a.rs"] {
        let plan = plan_cargo_in(
            &root,
            &["--changed-file", changed, "--config", "dependent.yml"],
        );
        assert_eq!(
            selected_files(&plan),
            ["app/tests/a.rs", "app/tests/b.rs", "client/tests/a.rs"],
            "{changed}: {plan:#}"
        );
        assert!(
            plan["fallback_reason"].as_str().is_some_and(|reason| {
                reason.contains("`tool/src/lib.rs` has an unresolved fixture read at line 1")
                    && reason.contains("no configured Cargo package owns it")
            }),
            "{changed}: {plan:#}"
        );
    }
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
fn changed_unowned_files_keep_the_previous_selection() {
    let root = cargo_workspace_fixture().with_file_name("uncertainty-unowned");
    for file in [
        "loose/macro_def.rs",
        "loose/fixture_read.rs",
        "loose/include.rs",
        "loose/test_macro.rs",
        "loose/parse_failure.rs",
    ] {
        let plan = plan_cargo_in(&root, &["--changed-file", file]);
        assert!(selected_files(&plan).is_empty(), "{file}: {plan:#}");
        assert_eq!(plan["fallback_triggered"], false, "{file}: {plan:#}");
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

// Overrides keep the previous classification, which cannot name the packages
// that run an unconfigured crate and so selects the configured suite.
#[test]
fn path_patches_keep_the_configured_suite_for_unconfigured_readers() {
    for (fixture, changed, reader) in [
        ("patched-reader", "tool/src/lib.rs", "`tool/src/lib.rs`"),
        ("patched-reader", "input.txt", "`tool/src/lib.rs`"),
        ("member-config-patch", "app/tests/a.rs", "`tool/src/lib.rs`"),
        ("patch-transitive", "app/tests/a.rs", "`vendor/bar/src/lib.rs`"),
    ] {
        let root = cargo_workspace_fixture().with_file_name(fixture);
        let plan = plan_cargo_in(&root, &["--changed-file", changed]);
        assert_eq!(
            selected_files(&plan),
            ["app/tests/a.rs", "app/tests/b.rs"],
            "{fixture}: {plan:#}"
        );
        let reason = plan["fallback_reason"].as_str().unwrap();
        assert!(
            reason.contains(reader)
                && reason.contains("has an unresolved fixture read at line")
                && reason.contains("no configured Cargo package owns it"),
            "{fixture}: {reason}"
        );
    }
}

fn fixture(name: &str) -> PathBuf {
    cargo_workspace_fixture().with_file_name(name)
}

fn selection(name: &str, changed: &str) -> String {
    let plan = plan_cargo_in(&fixture(name), &["--changed-file", changed]);
    let reasons: Vec<_> = plan["fallback_reason"]
        .as_str()
        .map(|reason| reason.split("; ").collect())
        .unwrap_or_default();
    serde_json::to_string_pretty(&serde_json::json!({
        "files": selected_files(&plan),
        "reasons": reasons,
    }))
    .unwrap()
}

// `price.rs` is read by the static forms, `tax.rs` by none of them, and
// `notes.txt` is not Rust, so nothing may be dropped for it.
#[test]
fn reads_and_macros_decide_what_a_change_can_reach() {
    for (key, file) in [
        ("read", "core/src/price.rs"),
        ("unread", "core/src/tax.rs"),
        ("data", "core/notes.txt"),
    ] {
        insta::assert_snapshot!(format!("targets-{key}"), selection("read-targets", file));
    }
}

#[test]
fn a_file_several_packages_compile_counts_for_each() {
    for (key, file) in [("data", "data/values.txt"), ("other", "third/src/lib.rs")] {
        insta::assert_snapshot!(format!("shared-{key}"), selection("shared-helper", file));
    }
}

#[test]
fn changes_without_a_configured_owner_keep_the_configured_suite() {
    for (name, file) in [
        ("unconfigured-owner", "dep/test-cases/input.json"),
        ("unconfigured-owner", "dep/Cargo.toml"),
        ("workspace-root-unselected", "test-cases/input.json"),
    ] {
        let plan = plan_cargo_in(&fixture(name), &["--changed-file", file]);
        let files = selected_files(&plan);
        assert_eq!(files.len(), 2, "{name} {file}: {plan:#}");
        assert_eq!(plan["fallback_triggered"], true, "{name} {file}: {plan:#}");
    }
}

#[test]
fn a_deleted_file_without_a_configured_owner_keeps_the_configured_suite() {
    let root = fixture("unconfigured-owner");
    let patch = root.join("delete-dep.patch");
    let plan = plan_cargo_in(&root, &["--diff", patch.to_str().unwrap()]);
    assert_eq!(
        selected_files(&plan),
        ["app/tests/other.rs", "app/tests/t.rs"],
        "{plan:#}"
    );
}

#[test]
fn overrides_keep_direct_changes_and_uncertain_files_as_before() {
    for (key, file) in [
        ("manifest", "first/Cargo.toml"),
        ("source", "first/tests/t.rs"),
    ] {
        insta::assert_snapshot!(format!("override-{key}"), selection("override-direct", file));
    }
}

#[test]
fn an_ownerless_file_does_not_trigger_the_unaccounted_fallback() {
    let plan = plan_cargo_in(
        &fixture("unaccounted-loose"),
        &[
            "--environment",
            "ci",
            "--changed-file",
            "shared/tests/disabled.rs",
        ],
    );
    assert!(selected_files(&plan).is_empty(), "{plan:#}");
    assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
}

// Neither change proves which packages it belongs to, so the macro calls that
// `tax.rs` alone leaves out stay selected.
#[test]
fn a_deleted_file_and_a_rust_fixture_keep_every_uncertain_file() {
    let root = fixture("read-targets");
    let patch = root.join("delete-tax.patch");
    for (arguments, why) in [
        (
            ["--diff", patch.to_str().unwrap()],
            "a changed file was deleted",
        ),
        (
            ["--changed-file", "core/fixtures/sample.rs"],
            "a changed file was not an owned Rust source",
        ),
    ] {
        let plan = plan_cargo_in(&root, &arguments);
        let files = selected_files(&plan);
        assert!(
            files.contains(&"quiet/print/tests/t.rs"),
            "{why}: {plan:#}"
        );
        let reason = plan["fallback_reason"].as_str().unwrap();
        assert!(reason.contains(why), "{why}: {reason}");
    }
}
