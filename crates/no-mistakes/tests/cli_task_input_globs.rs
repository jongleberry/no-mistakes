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

fn selections(fixture: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(fixture);
    let mut table = String::new();
    let mut warnings = std::collections::BTreeSet::new();
    for file in FILES {
        assert!(root.join(file).is_file(), "missing fixture file {file}");
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["impacted-checks", "--format", "json", "--lock-timeout", "0"])
            .arg("--root")
            .arg(&root)
            .args(["--changed-file", file])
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
    insta::assert_snapshot!(selections("turbo-task-input-globs"));
}

#[test]
fn nx_task_input_globs_select_what_nx_hashes() {
    insta::assert_snapshot!(selections("nx-task-input-globs"));
}
