// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
//! `--tsconfig` reads an `extends` value as the lookup without the option does.

use std::path::PathBuf;
use std::process::Command;

fn dependents(tsconfig: Option<&str>) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/ts-resolver/load-tsconfig-extends-dotted-stem");
    let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    command
        .args(["dependents", "src/lib.ts", "--format", "paths"])
        .args(["--lock-timeout", "0"])
        .arg("--root")
        .arg(&root);
    if let Some(tsconfig) = tsconfig {
        command.arg("--tsconfig").arg(root.join(tsconfig));
    }
    let output = command.output().expect("no-mistakes binary should run");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn tsconfig_flag_follows_a_dotted_base_without_its_json_suffix() {
    let found = dependents(None);
    assert!(found.contains("src/app.ts"), "{found}");
    assert_eq!(dependents(Some("tsconfig.json")), found);
    assert_eq!(dependents(Some("config-dir.json")), found);
}
