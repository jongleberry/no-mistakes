// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

#[test]
fn shell_boundaries_preserve_only_proven_local_images() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/container-image-policy/shell-boundaries.yml"
    ));
    let report = scan(source);
    let actual = report
        .findings
        .iter()
        .map(|f| format!("{} {}", f.line, f.target.as_deref().unwrap()))
        .collect::<Vec<_>>()
        .join("\n");
    insta::assert_snapshot!("shell_boundaries", actual);
}

#[test]
fn only_builtin_set_exports_docker_hosts_automatically() {
    let report = scan(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/container-image-policy/set-export.yml"
    )));
    let targets = report
        .findings
        .iter()
        .map(|f| f.target.as_deref())
        .collect::<Vec<_>>();
    assert_eq!(targets, [Some("redis:7"), Some("redis:builtin")]);
}
