use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn invoke(config: &str, file: &str, format: &str) -> std::process::Output {
    let root = fixture("python-runner");
    run(&[
        "tests",
        "targets",
        "python",
        file,
        "--root",
        root.to_str().unwrap(),
        "--config",
        config,
        "--format",
        format,
    ])
}

#[test]
fn python_runner_commands() {
    let file = "service/tests/test_message.py";
    for (config, command) in [
        (
            "django.yml",
            "python -m django test tests.test_message --settings=settings",
        ),
        ("pytest.yml", "pytest tests/test_message.py"),
        ("unittest.yml", "python -m unittest tests.test_message"),
    ] {
        let output = invoke(config, file, "json");
        let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(report["tests"][0]["targets"][0]["cwd"], "service");
        assert_eq!(report["warnings"], serde_json::json!([]));
        let rendered = stdout(&invoke(config, file, "commands"));
        assert!(rendered.contains(command), "{rendered}");
    }
    assert_eq!(
        stdout(&invoke("root.yml", "tests/test_message.py", "commands")),
        "python -m django test tests.test_message --settings=settings\n"
    );
}

#[test]
fn python_runner_warning_is_local_to_the_test() {
    let config = ".no-mistakes.yml";
    let output = invoke(config, "tests/test_message.py", "commands");
    assert!(output.status.success());
    assert_eq!(stdout(&output), "pytest tests/test_message.py\n");
    assert!(String::from_utf8_lossy(&output.stderr).contains("tests.python.runner"));
    let report: Value = serde_json::from_str(&stdout(&invoke(
        config,
        "plugin/tests/test_message.py",
        "json",
    )))
    .unwrap();
    assert_eq!(report["warnings"], serde_json::json!([]));
}

#[test]
fn python_runner_errors_name_the_setting() {
    for (config, option) in [
        ("bogus.yml", "tests.python.runner"),
        ("missing.yml", "tests.python.settingsModule"),
    ] {
        let output = invoke(config, "service/tests/test_message.py", "commands");
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains(option));
    }
}

#[test]
fn python_runner_warning_requires_an_import() {
    for (file, count) in [
        ("tests/test_forms.py", 1),
        ("tests/test_dates.py", 1),
        ("tests/test_plain.py", 0),
    ] {
        let report: Value =
            serde_json::from_str(&stdout(&invoke(".no-mistakes.yml", file, "json"))).unwrap();
        assert_eq!(
            report["warnings"].as_array().unwrap().len(),
            count,
            "{file}"
        );
    }
}

#[test]
fn python_runner_recognizes_pytest_setup_but_not_comments() {
    for package in [
        "ini_options",
        "toml_options",
        "configure",
        "bootstrap",
        "plugin_list",
        "plugin_arg",
        "comments",
        "disabled",
        "disabled_module",
        "dependency_only",
    ] {
        let file = format!("{package}/test_setup.py");
        let output = invoke(".no-mistakes.yml", &file, "json");
        let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(report["tests"][0]["testFile"], file, "{report}");
        let warnings = report["warnings"].as_array().unwrap();
        assert_eq!(
            warnings.len(),
            usize::from(matches!(
                package,
                "comments" | "disabled" | "disabled_module" | "dependency_only"
            )),
            "{package}: {report}"
        );
    }
}

#[test]
fn python_runner_unittest_ignores_pytest_settings() {
    let output = invoke(".no-mistakes.yml", "ini_options/tests.py", "commands");
    assert_eq!(stdout(&output), "python -m unittest ini_options.tests\n");
    let warning = String::from_utf8_lossy(&output.stderr);
    assert!(
        warning.contains("unittest") && warning.contains("tests.python.runner"),
        "{warning}"
    );
}

#[test]
fn python_runner_groups_two_tests_from_the_package_directory() {
    use serde_json::json;
    let root = fixture("python-runner");
    for (config, base, args) in [
        ("pytest.yml", json!(["pytest"]), json!([])),
        (
            "unittest.yml",
            json!(["python", "-m", "unittest"]),
            json!([]),
        ),
        (
            "django.yml",
            json!(["python", "-m", "django", "test"]),
            json!(["--settings=settings"]),
        ),
    ] {
        let files = if config == "django.yml" {
            json!(["tests.test_alpha", "tests.test_beta"])
        } else {
            json!(["tests/test_alpha.py", "tests/test_beta.py"])
        };
        for package in [".", "service"] {
            let mut group = json!({"runner":"python", "config":package,
                "base_command":base, "runner_args":args, "test_files":files});
            let (config, prefix) = if package == "service" {
                group["cwd"] = json!(package);
                (config.to_owned(), "service/")
            } else if config == "django.yml" {
                ("root.yml".to_owned(), "")
            } else {
                (format!("root-{config}"), "")
            };
            let output = run(&[
                "tests",
                "plan",
                "python",
                "--root",
                root.to_str().unwrap(),
                "--config",
                &config,
                "--changed-file",
                &format!("{prefix}tests/test_alpha.py"),
                "--changed-file",
                &format!("{prefix}tests/test_beta.py"),
                "--format",
                "json",
            ]);
            let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
            assert_eq!(plan["execution_targets"], json!([group]), "{config}");
        }
    }
}

#[cfg(unix)]
#[test]
fn python_runner_unreadable_conftest_is_local_and_advisory() {
    use std::os::unix::fs::PermissionsExt;
    let project = crate::saved_fixture::materialize_path(&fixture("python-runner"));
    let root = project.path();
    let blocked = root.join("configure/conftest.py");
    std::fs::set_permissions(&blocked, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::File::open(blocked).is_ok() {
        // Privileged test processes can still read mode 000 files.
        return;
    }
    for package in ["bootstrap", "configure"] {
        let file = format!("{package}/test_setup.py");
        let output = run(&[
            "tests",
            "targets",
            "python",
            &file,
            "--root",
            root.to_str().unwrap(),
            "--format",
            "commands",
        ]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "{stderr}");
        assert_eq!(stdout(&output), format!("pytest {file}\n"));
        assert_eq!(
            stderr.contains("configure/conftest.py"),
            package == "configure",
            "{stderr}"
        );
        assert_eq!(
            stderr.contains("Cannot check Django pytest setup"),
            package == "configure",
            "{stderr}"
        );
    }
}
