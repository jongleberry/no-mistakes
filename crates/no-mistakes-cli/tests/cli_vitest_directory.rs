use crate::common::{fixture, run, stdout};

#[test]
fn vitest_working_directory_commands() {
    let root = fixture("vitest-working-directory");
    let plan = |config: &str| {
        run(&[
            "tests",
            "plan",
            "vitest",
            "--root",
            root.to_str().unwrap(),
            "--config",
            root.join(config).to_str().unwrap(),
            "--changed-file",
            "pkg/src/count.ts",
            "--format",
            "commands",
        ])
    };
    for (config, command) in [
        (
            "before.yml",
            "vitest --config pkg/vite.config.ts pkg/src/count.test.ts",
        ),
        (
            "root.yml",
            "vitest --config pkg/root.config.ts pkg/src/count.test.ts",
        ),
        (
            ".no-mistakes.yml",
            "(cd ./pkg && vitest --config vite.config.ts src/count.test.ts)",
        ),
    ] {
        let output = plan(config);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(stdout(&output).trim(), command);
    }
    for config in ["invalid-missing.yml", "outside.yml"] {
        let output = plan(config);
        assert!(!output.status.success());
        let message = String::from_utf8_lossy(&output.stderr);
        assert!(
            message.contains("tests.vitest.workingDirectories")
                && message.contains("root-relative directory"),
            "{message}"
        );
    }
}
