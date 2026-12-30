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
    ] {
        let file = format!("{package}/test_setup.py");
        let output = invoke(".no-mistakes.yml", &file, "json");
        let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(report["tests"][0]["testFile"], file, "{report}");
        let warnings = report["warnings"].as_array().unwrap();
        assert_eq!(
            warnings.len(),
            usize::from(package == "comments"),
            "{package}: {report}"
        );
    }
}
