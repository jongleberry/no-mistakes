//! The query commands follow imports into built-in skipped folders, and
//! `check` keeps the file set it had.

use std::path::Path;
use std::process::Command;

fn run(program: &str, root: &Path, args: &[&str]) -> std::process::Output {
    let mut command = Command::new(program);
    command.args(args).current_dir(root);
    command.output().expect("run command")
}

/// The reports of each command over a Git copy of the fixture.
fn reports(commands: &[&[&str]]) -> String {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/imported-skipped-files/fixture");
    let copy = crate::saved_fixture::materialize_path(&source);
    let root = copy.path().canonicalize().unwrap();
    assert!(run("git", &root, &["init", "-q"]).status.success());
    assert!(run("git", &root, &["add", "-A"]).status.success());

    commands
        .iter()
        .map(|args| {
            let output = run(env!("CARGO_BIN_EXE_no-mistakes"), &root, args);
            format!(
                "$ no-mistakes {}\n{}",
                args.join(" "),
                String::from_utf8_lossy(&output.stdout)
                    .replace(&root.display().to_string(), "<root>")
            )
        })
        .collect()
}

#[test]
fn reverse_queries_count_an_imported_skipped_file_as_a_user() {
    insta::assert_snapshot!(reports(&[
        &["importers", "src/config.ts"],
        &["importers", "src/config.ts", "--tests"],
        &["exports-of", "src/config.ts"],
        &["dead-exports", "src/config.ts"],
        &["call-sites", "src/config.ts", "read"],
    ]));
}

#[test]
fn check_graph_rules_keep_their_findings() {
    insta::assert_snapshot!(reports(&[&["check", "--config", "check.yml"]]));
}
