use super::*;

const MANUAL: &str = "path missing from disk and Git inputs. Results may be incomplete. Check the spelling or, for a rename, pass the new path or the diff containing the rename.";

#[test]
fn a_changed_file_that_never_existed_is_a_warning() {
    let fixture = repository();
    let root = fixture.path();
    let known = ["src/b.ts", "src/new.ts", "src/staged.ts", "src/unstaged.ts"];
    let unknown = json!([{
        "type": "unknown-changed-file",
        "message": MANUAL,
        "file": "scr/b.ts",
    }]);

    let ci = |files: &[&str]| {
        let args = [&["ci", "impact", "--json"], files].concat();
        report(root, &args)["warnings"].clone()
    };
    assert_eq!(ci(&known), json!([]));
    assert_eq!(
        ci(&["src/b.ts", "scr/b.ts", "scr/b.ts"]),
        json!([{ "path": "scr/b.ts", "message": UNKNOWN }])
    );

    let checks = |files: &[&str]| {
        let args = [&["impacted-checks", "--json"], files].concat();
        report(root, &args)["warnings"].clone()
    };
    assert_eq!(checks(&known), json!([]));
    assert_eq!(checks(&["src/b.ts", "scr/b.ts"]), unknown);

    let plan = |files: &[&str]| {
        let mut args = vec!["tests", "plan", "vitest", "--json"];
        args.extend(files.iter().flat_map(|file| ["--changed-file", *file]));
        report(root, &args)["warnings"].clone()
    };
    assert_eq!(plan(&known), json!([]));
    assert_eq!(plan(&["src/b.ts", "scr/b.ts"]), unknown);
}

#[test]
fn the_paths_format_prints_the_warning_to_stderr() {
    let fixture = repository();
    for command in [
        &["ci", "impact", "scr/b.ts"][..],
        &["impacted-checks", "scr/b.ts"],
        &["tests", "plan", "vitest", "--changed-file", "scr/b.ts"],
    ] {
        let output = run(fixture.path(), &[command, &["--format", "paths"]].concat());
        assert_eq!(output.status.code(), Some(0), "{command:?}: {output:?}");
        assert!(output.stdout.is_empty(), "{command:?}: {output:?}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        let message = if command[0] == "ci" { UNKNOWN } else { MANUAL };
        let expected = format!("warning: scr/b.ts: {message}");
        assert!(stderr.lines().any(|line| line == expected), "{stderr}");
    }
}

#[test]
fn committed_rename_warns_for_old_path_and_selects_for_both_suggested_inputs() {
    let fixture = materialize_path(&case().join("renamed"));
    let root = fixture.path();
    git(root, &["init", "-q"]);
    git(root, &["add", "new.ts"]);
    git(root, &["mv", "new.ts", "old.ts"]);
    git(root, &["commit", "-qm", "base"]);
    git(root, &["mv", "old.ts", "new.ts"]);
    git(root, &["commit", "-qm", "rename"]);

    let plan = |input: &[&str]| {
        let args = [
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold",
            "off",
            "--format",
            "paths",
        ];
        let output = run(root, &[&args[..], input].concat());
        assert!(output.status.success(), "{output:?}");
        output
    };
    let old = plan(&["--changed-file", "old.ts"]);
    assert!(old.stdout.is_empty());
    assert!(String::from_utf8(old.stderr)
        .unwrap()
        .contains(&format!("warning: old.ts: {MANUAL}")));
    for input in [["--changed-file", "new.ts"], ["--base", "HEAD^"]] {
        let output = plan(&input);
        assert_eq!(
            String::from_utf8(output.stdout).unwrap().trim(),
            "answer.test.ts"
        );
    }
}
