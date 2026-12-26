use std::path::PathBuf;
use std::process::Command;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/drop-rename")
}

#[test]
fn postgres_supplement_tracks_unqualified_drops_and_table_renames() {
    let root = fixture();
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("drop-rename.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let warnings = report["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().any(|warning| {
            warning
                .as_str()
                .is_some_and(|text| text.contains("table:public.legacy_unqualified (presence)"))
        }),
        "{report}"
    );
    assert!(
        warnings.iter().any(|warning| {
            warning
                .as_str()
                .is_some_and(|text| text.contains("table:public.active_old (presence)"))
        }),
        "{report}"
    );
    assert!(
        !warnings.iter().any(|warning| {
            warning
                .as_str()
                .is_some_and(|text| text.contains("table:public.recreated_tbl (presence)"))
        }),
        "{report}"
    );
}
