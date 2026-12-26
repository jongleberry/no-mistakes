use crate::common::{run, stdout};
use std::path::Path;

#[test]
fn kotlin_commands_warn_only_for_requested_uncertain_tasks() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/napi/kotlin-orchard"),
    );
    for (package, task, warn) in [
        ("grove", "jvmTest", false),
        ("mill", "desktopTest", false),
        ("shed", "test", true),
        ("field", "test", true),
        ("basket", "test", true),
        ("press", "test", true),
    ] {
        let file = format!("{package}/src/commonTest/kotlin/PearTest.kt");
        for mode in ["plan", "targets"] {
            let mut args = vec![
                "tests",
                mode,
                "kotlin",
                "--root",
                root.to_str().unwrap(),
                "--format",
                "commands",
            ];
            if mode == "plan" {
                args.push("--changed-file");
            }
            args.push(&file);
            let output = run(&args);
            let err = String::from_utf8_lossy(&output.stderr);
            assert!(output.status.success(), "{err}");
            assert_eq!(
                stdout(&output).trim(),
                format!("gradle -p {package} {task} --tests PearTest")
            );
            assert_eq!(
                err.contains("Cannot determine a unique JVM test task"),
                warn,
                "{err}"
            );
        }
    }
}
