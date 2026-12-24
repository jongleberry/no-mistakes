// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
//! Which glob forms of a Turbo or Nx task input select each fixture file. Every form is one
//! check command in the fixture, so the checks a changed file selects are the forms matching it.

use std::fmt::Write;
use std::path::PathBuf;
use std::process::Command;

const FILES: &[&str] = &[
    "apps/web/README.md",
    "apps/web/package.json",
    "apps/web/docs/guide.md",
    "apps/web/src/a.ts",
    "apps/web/src/a.spec.ts",
    "apps/web/src/.hidden.ts",
    "apps/web/src/one/b.ts",
    "apps/web/src/one/two/c.ts",
    "apps/web/src/(one)/d.ts",
    "apps/[id]/page.ts",
    "shared/env/root.env",
    "shared/env/nested/deep.env",
    "shared/web/conf.json",
];

/// A file of every project, and files a dependency's named input leaves out.
const DEPENDENCY_FILES: &[&str] = &[
    "libs/ui/src/a.ts",
    "libs/ui/src/a.spec.ts",
    "libs/ui/docs/a.md",
    "libs/core/src/a.ts",
    "libs/core/src/a.spec.ts",
    "libs/tokens/src/a.ts",
    "libs/tokens/docs/a.md",
    "libs/unrelated/src/a.ts",
    "libs/admin/src/a.ts",
    "apps/web/src/a.ts",
    "shared/web.env",
    "examples/demo/src/a.ts",
];

const LERNA_FILES: &[&str] = &[
    "modules/ui/src/a.ts",
    "modules/web/src/a.ts",
    "modules/unrelated/src/a.ts",
    "modules/broken/src/a.ts",
];

/// A file of a readable project, and of the one that cannot be read.
const UNREADABLE_FILES: &[&str] = &[
    "libs/good/src/a.ts",
    "libs/two/src/a.ts",
    "libs/part/src/a.ts",
    "libs/bad/src/a.ts",
];

const ROOT_FILES: &[&str] = &["src/a.ts", "libs/lib/src/a.ts", "libs/other/src/a.ts"];

/// Libraries `apps/web` imports, one it has a file of but no import, and one it never names.
const IMPORTED_FILES: &[&str] = &[
    "apps/web/src/main.ts",
    "libs/ui/src/index.ts",
    "libs/core/src/index.ts",
    "libs/types/src/index.ts",
    "libs/lazy/src/index.ts",
    "libs/spec-only/src/index.ts",
    "libs/core/src/unused.ts",
    "libs/unrelated/src/index.ts",
];

fn selections(fixture: &str, files: &[&str]) -> String {
    selections_with(fixture, None, files)
}

fn selections_with(fixture: &str, config: Option<&str>, files: &[&str]) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(fixture);
    let mut table = String::new();
    let mut warnings = std::collections::BTreeSet::new();
    for file in files {
        assert!(root.join(file).is_file(), "missing fixture file {file}");
        let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
        command
            .args(["impacted-checks", "--format", "json", "--lock-timeout", "0"])
            .arg("--root")
            .arg(&root)
            .args(["--changed-file", file]);
        if let Some(config) = config {
            command.arg("--config").arg(root.join(config));
        }
        let output = command
            .output()
            .expect("no-mistakes binary should run");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        writeln!(table, "{file}").unwrap();
        for check in report["checks"].as_array().unwrap() {
            writeln!(table, "  {}", check["name"].as_str().unwrap()).unwrap();
        }
        for warning in report["warnings"].as_array().unwrap() {
            warnings.insert(warning["message"].as_str().unwrap().to_string());
        }
    }
    writeln!(table, "warnings").unwrap();
    for warning in warnings {
        writeln!(table, "  {warning}").unwrap();
    }
    table
}

#[test]
fn turbo_task_input_globs_select_what_turbo_hashes() {
    insta::assert_snapshot!(selections("turbo-task-input-globs", FILES));
}

#[test]
fn nx_task_input_globs_select_what_nx_hashes() {
    insta::assert_snapshot!(selections("nx-task-input-globs", FILES));
}

#[test]
fn nx_dependency_inputs_select_dependency_projects() {
    insta::assert_snapshot!(selections("nx-dependency-inputs", DEPENDENCY_FILES));
}

#[test]
fn nx_dependency_inputs_read_lerna_packages() {
    insta::assert_snapshot!(selections("nx-dependency-inputs-lerna", LERNA_FILES));
}

#[test]
fn nx_patterns_widen_over_an_unreadable_project() {
    insta::assert_snapshot!(selections("nx-dependency-inputs-unreadable", UNREADABLE_FILES));
}

#[test]
fn nx_tag_patterns_widen_over_a_bad_tags_list() {
    insta::assert_snapshot!(selections("nx-dependency-inputs-bad-tags", UNREADABLE_FILES));
}

#[test]
fn nx_entrypoints_select_what_task_inputs_leave_to_imports() {
    insta::assert_snapshot!(selections("nx-import-dependencies", IMPORTED_FILES));
}

#[test]
fn nx_entrypoints_follow_aliases_that_a_project_config_extends() {
    let files = &["libs/ui/src/index.ts"];
    insta::assert_snapshot!(selections("nx-import-dependencies-base-tsconfig", files));
}

#[test]
fn nx_import_warning_needs_analysis_a_walk_and_a_partial_selection() {
    let file = &["libs/core/src/index.ts"];
    let mut table = String::new();
    for (fixture, config) in [
        ("nx-import-dependencies", "configs/source-analysis-off.yml"),
        ("nx-import-dependencies", "configs/named-only.yml"),
        ("nx-import-dependencies", "configs/no-such-project.yml"),
        ("nx-import-dependencies", "configs/whole-workspace.yml"),
        ("nx-import-dependencies-no-plugin", ".no-mistakes.yml"),
        ("nx-import-dependencies-no-plugin", "configs/plugins-config.yml"),
    ] {
        // The no-plugin fixture has no library of its own to change.
        let file: &[&str] = if fixture == "nx-import-dependencies" {
            file
        } else {
            &["apps/web/project.json"]
        };
        writeln!(table, "== {config}").unwrap();
        table.push_str(&selections_with(fixture, Some(config), file));
    }
    insta::assert_snapshot!(table);
}

#[test]
fn nx_dependency_inputs_do_not_assume_the_root_project() {
    insta::assert_snapshot!(selections("nx-dependency-inputs-root", ROOT_FILES));
}
