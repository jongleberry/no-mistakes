use crate::common::{fixture, run, stdout};

#[test]
fn go_context_filters_imports_and_expands_only_workspace_members() {
    let root = fixture("go-context");
    let config =
        no_mistakes::config::v2::load_v2_config(&root, Some(&root.join("default.yml"))).unwrap();
    assert_eq!(config.tests.go.modules, ["app"]);
    let path = root.to_str().unwrap();
    let output = run(&[
        "dependents",
        "app/ink/pen.go",
        "--root",
        path,
        "--format",
        "paths",
    ]);
    assert!(output.status.success());
    assert_eq!(
        stdout(&output).trim(),
        "app/ink/pen_test.go\napp/reader/active_linux_amd64.go"
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("app/reader/malformed.go"));
    let output = run(&[
        "tests",
        "plan",
        "go",
        "--root",
        path,
        "--changed-file",
        "extra/size.go",
        "--format",
        "commands",
    ]);
    assert!(output.status.success());
    assert_eq!(stdout(&output).trim(), "go test ./extra");
    let default = run(&[
        "tests",
        "plan",
        "go",
        "--root",
        path,
        "--config",
        "default.yml",
        "--changed-file",
        "extra/size.go",
        "--format",
        "commands",
    ]);
    assert!(default.status.success());
    assert!(stdout(&default).trim().is_empty());
}
