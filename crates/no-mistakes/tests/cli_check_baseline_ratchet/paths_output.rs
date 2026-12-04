use super::{fixture, invoke};

#[test]
fn paths_output_resolves_a_workflow_command_like_filename_without_a_baseline() {
    let fixture = super::super::saved_fixture::materialize_path(&fixture("paths-output"));
    let source = fixture.path().join("::notice.ts");
    std::fs::rename(fixture.path().join("comment.ts"), &source).unwrap();

    let output = invoke(fixture.path(), "paths", &[]);
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let (file, _) = stdout.trim_end().rsplit_once(':').unwrap();
    assert_eq!(file, "./::notice.ts");
    assert_eq!(
        fixture.path().join(file).canonicalize().unwrap(),
        source.canonicalize().unwrap()
    );
}
