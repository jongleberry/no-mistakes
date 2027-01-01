use crate::common::run;
use serde_json::Value;
use std::path::Path;

fn query(runner: &str, mode: &str, file: &str) -> Value {
    fixture_query("runnable-classes", runner, mode, file)
}

fn fixture_query(fixture: &str, runner: &str, mode: &str, file: &str) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/napi")
        .join(fixture)
        .canonicalize()
        .unwrap();
    let mut args = vec![
        "tests",
        mode,
        runner,
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ];
    if mode == "plan" {
        args.extend(["--full-suite-threshold", "off", "--changed-file"]);
    }
    args.push(file);
    let result = run(&args);
    assert!(result.status.success(), "{result:?}");
    serde_json::from_slice(&result.stdout).unwrap()
}

#[test]
fn runnable_inherited_cases_cross_packages_and_abstract_intermediates() {
    for (runner, base, direct, indirect, intermediate) in [
        (
            "java",
            "java/base/BaseTest.java",
            "java/leaf/DirectTest.java",
            "java/leaf/AmountTest.java",
            "java/mid/MiddleTest.java",
        ),
        (
            "php",
            "php/tests/Base.php",
            "php/tests/FirstTest.php",
            "php/tests/AmountTest.php",
            "php/tests/Second.php",
        ),
    ] {
        let plan = query(runner, "plan", base);
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        let tests = plan["selected_tests"].as_array().unwrap();
        assert_eq!(tests.len(), 2, "{plan}");
        assert!(tests.iter().any(|t| t["test_file"] == direct));
        let leaf = tests.iter().find(|t| t["test_file"] == indirect).unwrap();
        assert_eq!(
            leaf["reasons"][0]["path"],
            serde_json::json!([base, intermediate, indirect])
        );
    }
    let kotlin = query("kotlin", "plan", "kt/BaseTest.kt");
    assert!(kotlin["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["test_file"] == "kt/AmountTest.kt"));
}

#[test]
fn runnable_commands_keep_custom_suites_and_ambiguous_sources() {
    for (runner, file, expected) in [
        ("java", "java/base/BaseTest.java", false),
        ("java", "java/leaf/HelperTest.java", false),
        ("java", "java/leaf/MultiTest.java", true),
        ("java", "java/annotated/NestedTest.java", true),
        ("java", "java/annotated/SuiteTest.java", true),
        ("java", "java/annotated/RunnerTest.java", true),
        ("java", "java/annotated/ContainerTest.java", true),
        ("php", "suites/tests/Explicit.php", true),
        ("java", "java/leaf/DirectTest.java", true),
        ("kotlin", "kt/BaseTest.kt", false),
        ("kotlin", "kt/ExtraTest.kt", true),
        ("php", "php/tests/Base.php", false),
        ("php", "php/tests/Helper.php", false),
        ("php", "php/tests/ProviderMock.php", false),
        ("php", "php/tests/AddTest.php", true),
        ("php", "custom/tests/ExampleCheck.php", true),
    ] {
        let result = query(runner, "targets", file);
        assert_eq!(
            result["tests"].as_array().unwrap().len(),
            usize::from(expected),
            "{file}: {result}"
        );
    }
    // VSTest already widens inherited cases to a single project command.
    let plan = query("dotnet", "plan", "cs/Basis.cs");
    let targets = plan["execution_targets"].as_array().unwrap();
    assert_eq!(targets.len(), 1);
    assert_eq!(
        targets[0]["runner_args"],
        serde_json::json!(["cs/Checks.csproj", "--no-restore"])
    );
}

#[test]
fn runnable_same_package_users_prevent_module_fallback() {
    for (runner, base, concrete) in [
        (
            "java",
            "java/local/BaseTest.java",
            "java/local/LowTest.java",
        ),
        ("kotlin", "kt/BaseVatTest.kt", "kt/ImplTest.kt"),
        ("kotlin", "kt/BaseTest.kt", "kt/AmountTest.kt"),
        ("php", "php/tests/BaseTest.php", "php/tests/LowTest.php"),
        (
            "php",
            "php/tests/SharedChecks.php",
            "php/tests/TraitTest.php",
        ),
    ] {
        let plan = query(runner, "plan", base);
        let tests = plan["selected_tests"].as_array().unwrap();
        assert_eq!(tests.len(), 1, "{plan}");
        assert_eq!(tests[0]["test_file"], concrete, "{plan}");
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
    }
    assert_eq!(
        query("php", "plan", "php/tests/Helper.php")["fallback_triggered"],
        true
    );
}

#[test]
fn runnable_annotated_and_custom_suite_bases_select_only_descendants() {
    for (runner, base, expected) in [
        (
            "java",
            "java/annotated/BaseIT.java",
            vec!["java/annotated/ChildTest.java"],
        ),
        (
            "php",
            "custom/tests/TestCase.php",
            vec!["custom/tests/ExampleCheck.php"],
        ),
        (
            "php",
            "suites/tests/TestCase.php",
            vec![
                "suites/tests/Explicit.php",
                "suites/tests/Feature/FeatureTest.php",
                "suites/tests/Unit/UnitTest.php",
            ],
        ),
    ] {
        let plan = query(runner, "plan", base);
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        let mut files: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        files.sort_unstable();
        assert_eq!(files, expected, "{plan}");
        assert_eq!(
            query(runner, "targets", base)["tests"],
            serde_json::json!([])
        );
    }
}

#[test]
fn jvm_convention_calls_are_possible_even_with_a_confirmed_importer() {
    for (name, expected) in [
        ("Iterator", vec!["ForPair", "Loop"]),
        ("HasNext", vec!["ForPair", "Loop"]),
        ("Next", vec!["ForPair", "Loop"]),
        ("Component", vec!["ForPair", "Lambda", "Local"]),
        ("Skipped", vec![]),
        ("Read", vec!["Mutable", "ReadOnly"]),
        ("Write", vec!["Mutable"]),
        ("Provide", vec!["Mutable", "ReadOnly"]),
        ("Compare", vec!["Comparison"]),
        ("Index", vec!["Update"]),
        ("Store", vec!["Update"]),
        ("Text", vec!["Braces", "Spread", "Template"]),
        ("Ordinary", vec![]),
    ] {
        let file = format!("kt/ops/{name}.kt");
        let plan = fixture_query("jvm-conventions", "kotlin", "plan", &file);
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        let tests = plan["selected_tests"].as_array().unwrap();
        assert_eq!(tests.len(), expected.len() + 1, "{plan}");
        assert_eq!(tests[0]["test_file"], "kt/checks/ConfirmedTest.kt");
        assert_eq!(tests[0]["confidence"], "high");
        for (test, case) in tests[1..].iter().zip(expected) {
            assert_eq!(test["test_file"], format!("kt/ops/{case}Test.kt"), "{plan}");
            assert_eq!(test["confidence"], "low");
            assert_eq!(test["reasons"][0]["via"][0], "possible-kotlin-extension");
        }
    }
}

#[test]
fn jvm_convention_runner_names_select_concrete_subclasses() {
    for (runner, base, prefix, suffix) in [
        (
            "java",
            "java/base/ParamTest.java",
            "java/checks/Param",
            "java",
        ),
        (
            "java",
            "java/base/SpringTest.java",
            "java/checks/Spring",
            "java",
        ),
        (
            "java",
            "java/base/MockitoTest.java",
            "java/checks/Mockito",
            "java",
        ),
        ("kotlin", "kt/ops/BaseTest.kt", "kt/checks/", "kt"),
        ("kotlin", "kt/ops/SpringTest.kt", "kt/checks/Spring", "kt"),
        ("kotlin", "kt/ops/MockitoTest.kt", "kt/checks/Mockito", "kt"),
        ("kotlin", "kt/ops/EmptyTest.kt", "kt/checks/Empty", "kt"),
    ] {
        let plan = fixture_query("jvm-conventions", runner, "plan", base);
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        let tests = plan["selected_tests"].as_array().unwrap();
        assert_eq!(tests.len(), 2, "{plan}");
        for (test, name) in tests.iter().zip(["Child", "Second"]) {
            assert_eq!(
                test["test_file"],
                format!("{prefix}{name}Test.{suffix}"),
                "{plan}"
            );
            assert_eq!(test["confidence"], "high");
        }
    }
    for (runner, file) in [
        ("java", "java/base/CategoryTest.java"),
        ("kotlin", "kt/ops/CategoryTest.kt"),
        ("java", "java/base/GroupTest.java"),
        ("java", "java/base/AllTest.java"),
        ("java", "java/base/NestTest.java"),
        ("java", "java/base/OuterTest.java"),
        ("kotlin", "kt/ops/GroupTest.kt"),
    ] {
        let plan = fixture_query("jvm-conventions", runner, "plan", file);
        let tests = plan["selected_tests"].as_array().unwrap();
        assert_eq!(tests.len(), 1, "{plan}");
        assert_eq!(tests[0]["test_file"], file, "{plan}");
        let targets = fixture_query("jvm-conventions", runner, "targets", file);
        assert_eq!(
            targets["tests"].as_array().unwrap().len(),
            1,
            "{file}: {targets}"
        );
    }
    for (runner, base, children) in [
        (
            "java",
            "java/base/CustomTest.java",
            vec!["java/checks/CustomChildTest.java"],
        ),
        (
            "kotlin",
            "kt/ops/CustomTest.kt",
            vec![
                "kt/checks/CustomChildTest.kt",
                "kt/checks/CustomSecondTest.kt",
            ],
        ),
    ] {
        let plan = fixture_query("jvm-conventions", runner, "plan", base);
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        let tests = plan["selected_tests"].as_array().unwrap();
        assert_eq!(tests.len(), children.len() + 1, "{plan}");
        for file in std::iter::once(base).chain(children) {
            assert!(tests.iter().any(|test| test["test_file"] == file), "{plan}");
        }
    }
}

#[test]
fn jvm_qualified_and_aliased_runners_preserve_inherited_tests() {
    for (runner, dir, package, ext, ordinary) in [
        (
            "java",
            "java",
            "base",
            "java",
            &["Stubs", "Silent", "Robot"][..],
        ),
        (
            "kotlin",
            "kt",
            "ops",
            "kt",
            &["Stubs", "Strict", "Robot", "SpringAlias", "Params"][..],
        ),
    ] {
        for name in ordinary
            .iter()
            .copied()
            .chain(["Other", "Foreign", "Platform"])
        {
            let base = format!("{dir}/{package}/{name}Test.{ext}");
            let child = format!("{dir}/checks/{name}ChildTest.{ext}");
            let plan = fixture_query("jvm-conventions", runner, "plan", &base);
            assert_eq!(plan["fallback_triggered"], false, "{plan}");
            let tests = plan["selected_tests"].as_array().unwrap();
            assert!(
                tests.iter().any(|test| test["test_file"] == child),
                "{plan}"
            );
            let keep_base = !ordinary.contains(&name);
            assert_eq!(tests.len(), 1 + usize::from(keep_base), "{plan}");
            assert_eq!(
                tests.iter().any(|test| test["test_file"] == base),
                keep_base,
                "{plan}"
            );
        }
    }
}
