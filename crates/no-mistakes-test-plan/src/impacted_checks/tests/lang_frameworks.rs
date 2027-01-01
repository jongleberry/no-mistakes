use super::*;

fn lang_test_plan_fixture(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
}

#[test]
fn language_frameworks_emit_native_test_commands() {
    // Reuse the existing tests-plan fixtures so impacted-checks language
    // coverage stays on the same configured packages as `tests plan`.
    let cases: &[(&str, &[&str], &str)] = &[
        ("python-test-plan", &["app/users.py"], "pytest"),
        ("go-test-plan", &["pkg/ping.go"], "go test"),
        (
            "cargo-test-plan",
            &["app/src/lib.rs"],
            "cargo test --manifest-path app/Cargo.toml -p app",
        ),
        ("rails-test-plan", &["app/models/user.rb"], "bin/rails test"),
        (
            "php-test-plan",
            &["app/Http/Controllers/UserController.php"],
            "php artisan test",
        ),
        (
            "java-test-plan",
            &["src/main/java/com/example/User.java"],
            "mvn test",
        ),
        (
            "kotlin-test-plan",
            &["src/main/kotlin/com/example/User.kt"],
            "gradle test",
        ),
        ("elixir-test-plan", &["lib/my_app/user.ex"], "mix test"),
        ("dart-test-plan", &["lib/user.dart"], "dart test"),
    ];
    for (name, files, needle) in cases {
        let mut a = args(files);
        a.root = lang_test_plan_fixture(name);
        let (report, stats) = generate_impacted_checks_with_stats(&a).unwrap();
        let commands = command_strings(&report);
        assert!(
            commands.iter().any(|cmd| cmd.contains(needle)),
            "{name}: expected `{needle}` in {commands:?}"
        );
        assert!(
            stats.framework_discoveries >= 1,
            "{name}: expected a language framework discovery"
        );
        assert!(report.warnings.is_empty(), "{name}: {:?}", report.warnings);
    }
}

#[test]
fn framework_present_detects_configured_language_packages() {
    let cases = [
        ("python-test-plan", TestFramework::Python, TestFramework::Go),
        ("go-test-plan", TestFramework::Go, TestFramework::Python),
        (
            "cargo-test-plan",
            TestFramework::Cargo,
            TestFramework::Rails,
        ),
        ("rails-test-plan", TestFramework::Rails, TestFramework::Php),
        ("php-test-plan", TestFramework::Php, TestFramework::Cargo),
        ("java-test-plan", TestFramework::Java, TestFramework::Php),
        (
            "kotlin-test-plan",
            TestFramework::Kotlin,
            TestFramework::Php,
        ),
        (
            "elixir-test-plan",
            TestFramework::Elixir,
            TestFramework::Php,
        ),
        ("dart-test-plan", TestFramework::Dart, TestFramework::Php),
    ];
    for (name, present, absent) in cases {
        let root = lang_test_plan_fixture(name);
        let config = no_mistakes_core::config::v2::load_v2_config(&root, None)
            .expect("language test-plan fixtures ship a config");
        let visible = no_mistakes_core::codebase::ts_source::discover_visible_paths(&root);
        assert!(
            framework_present(&root, &config, present, &visible),
            "{name}: {present:?} should be present"
        );
        assert!(
            !framework_present(&root, &config, absent, &visible),
            "{name}: {absent:?} should be absent"
        );
    }
}

#[test]
fn nested_elixir_and_dart_commands_run_from_their_project_roots() {
    let cases = [
        (
            "elixir-nested-test-plan",
            "apps/web/lib/nested_demo/value.ex",
            "apps/web",
            "mix test test/value_test.exs",
        ),
        (
            "dart-nested-test-plan",
            "packages/app/lib/value.dart",
            "packages/app",
            "dart test test/value_test.dart",
        ),
    ];
    for (fixture_name, changed, cwd, expected) in cases {
        let mut a = args(&[changed]);
        a.root = lang_test_plan_fixture(fixture_name);
        let (report, _) = generate_impacted_checks_with_stats(&a).unwrap();
        let check = report
            .checks
            .iter()
            .find(|check| check.kind == CheckKind::Test)
            .unwrap_or_else(|| panic!("{fixture_name}: no test check in {report:#?}"));
        assert_eq!(check.cwd.as_deref(), Some(cwd), "{fixture_name}");
        assert_eq!(check.command.join(" "), expected, "{fixture_name}");
    }
}

#[test]
fn parent_and_absolute_root_spellings_keep_the_nested_cwd() {
    let cases = [
        (
            "elixir-nested-test-plan",
            "elixir-nested-parent-root",
            "apps/web/lib/nested_demo/value.ex",
            "apps/web",
            "mix test test/value_test.exs",
        ),
        (
            "dart-nested-test-plan",
            "dart-nested-parent-root",
            "packages/app/lib/value.dart",
            "packages/app",
            "dart test test/value_test.dart",
        ),
    ];
    for (plain_name, parent_name, changed, cwd, expected) in cases {
        let mut a = args(&[changed]);
        a.root = lang_test_plan_fixture(parent_name);
        let (report, _) = generate_impacted_checks_with_stats(&a).unwrap();
        let check = report
            .checks
            .iter()
            .find(|check| check.kind == CheckKind::Test)
            .unwrap_or_else(|| panic!("{parent_name}: no test check in {report:#?}"));
        assert_eq!(check.cwd.as_deref(), Some(cwd), "{parent_name}");
        assert_eq!(check.command.join(" "), expected, "{parent_name}");

        // An absolute spelling cannot be saved in a config file, so build it
        // from a materialized copy's own location.
        let saved = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(plain_name);
        let copy =
            no_mistakes_core::test_support::materialize_saved_fixture(&saved.join("fixture"));
        let root = copy.path().canonicalize().unwrap();
        let config = root.join(".no-mistakes.yml");
        let source = std::fs::read_to_string(&config).unwrap();
        let absolute = root.join(cwd).to_str().unwrap().replace('\\', "/");
        std::fs::write(&config, source.replace(cwd, &absolute)).unwrap();
        let mut a = args(&[changed]);
        a.root = root;
        let (report, _) = generate_impacted_checks_with_stats(&a).unwrap();
        let check = report
            .checks
            .iter()
            .find(|check| check.kind == CheckKind::Test)
            .unwrap_or_else(|| panic!("{plain_name} absolute: no test check in {report:#?}"));
        assert_eq!(check.cwd.as_deref(), Some(cwd), "{plain_name} absolute");
        assert_eq!(check.command.join(" "), expected, "{plain_name} absolute");
    }
}
