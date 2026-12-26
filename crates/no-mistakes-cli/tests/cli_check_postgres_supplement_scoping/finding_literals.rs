use std::path::PathBuf;
use std::process::Command;

#[test]
fn strict_replay_findings_never_print_source_literals() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/schema-gap-policy/finding-literals");
    for args in [vec!["--format", "json"], vec![]] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["check", "--root"])
            .arg(&root)
            .args([
                "--config",
                "schema-gap-finding-literals.yml",
                "--lock-timeout",
                "0",
            ])
            .args(&args)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        for sentinel in ["sentinel-credential-leak", "sentinel-unterminated-literal"] {
            assert!(
                !stdout.contains(sentinel) && !stderr.contains(sentinel),
                "{args:?} output leaked {sentinel}:\n{stdout}\n{stderr}"
            );
        }
        assert_eq!(output.status.code(), Some(1), "{args:?}");
    }
}
