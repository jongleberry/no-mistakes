use super::*;
use no_mistakes_core::config::v2::schema::NoMistakesConfig;
use no_mistakes_core::tests::TestFramework;
use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
use std::path::PathBuf;
use std::sync::Arc;

fn test_store() -> SourceStore {
    SourceStore::new(Arc::new(FileInventory::from_paths(&[])))
}

#[test]
fn python_source_under_configured_package_is_native() {
    let mut config = NoMistakesConfig::default();
    config.tests.python.packages = vec!["app".to_string()];
    assert!(is_language_native_change(
        TestFramework::Python,
        Path::new("/repo"),
        &config,
        "app/users.py",
        &test_store(),
    ));
    assert!(!is_language_native_change(
        TestFramework::Python,
        Path::new("/repo"),
        &config,
        "app/test_users.py",
        &test_store(),
    ));
}

#[test]
fn cargo_manifest_under_configured_package_is_native() {
    let mut config = NoMistakesConfig::default();
    config.tests.rust.packages = vec!["app".to_string()];
    assert!(is_language_native_change(
        TestFramework::Cargo,
        Path::new("/repo"),
        &config,
        "app/Cargo.toml",
        &test_store(),
    ));
}

#[test]
fn empty_language_roots_are_not_native() {
    let config = NoMistakesConfig::default();
    assert!(!is_language_native_change(
        TestFramework::Go,
        Path::new("/repo"),
        &config,
        "pkg/ping.go",
        &test_store(),
    ));
}

#[test]
fn owning_root_picks_longest_configured_prefix() {
    let mut config = NoMistakesConfig::default();
    config.tests.python.packages = vec!["app".to_string(), "app/users".to_string()];
    assert_eq!(
        owning_root(
            TestFramework::Python,
            Path::new("/repo"),
            &config,
            &PathBuf::from("/repo/app/users/views.py"),
        )
        .as_deref(),
        Some("app/users")
    );
}

#[test]
fn php_helpers_are_native_and_test_classes_are_not() {
    let mut config = NoMistakesConfig::default();
    config.tests.php.apps = vec![".".to_string(), "app".to_string()];
    for path in [
        "app/tests/Support/LoafFactory.php",
        "tests/Support/LoafFactory.php",
        "app/composer.json",
    ] {
        assert!(
            is_language_native_change(
                TestFramework::Php,
                Path::new("/repo"),
                &config,
                path,
                &test_store()
            ),
            "{path}"
        );
    }
    for path in ["app/tests/Unit/LoafTest.php", "tests/Unit/LoafTest.php"] {
        assert!(
            !is_language_native_change(
                TestFramework::Php,
                Path::new("/repo"),
                &config,
                path,
                &test_store()
            ),
            "{path}"
        );
    }
}

#[test]
fn java_source_under_configured_package_is_native() {
    let mut config = NoMistakesConfig::default();
    config.tests.java.packages = vec![".".to_string()];
    assert!(is_language_native_change(
        TestFramework::Java,
        Path::new("/repo"),
        &config,
        "src/main/java/com/example/User.java",
        &test_store(),
    ));
    for path in [
        "src/test/java/com/example/UserTest.java",
        "app/src/test/java/com/example/UserTests.java",
        "app/src/test/java/com/example/UserIT.java",
    ] {
        assert!(
            !is_language_native_change(
                TestFramework::Java,
                Path::new("/repo"),
                &config,
                path,
                &test_store()
            ),
            "{path}"
        );
    }
    for path in [
        "src/test/java/com/example/Helper.java",
        "app/src/test/java/com/example/Helper.java",
    ] {
        assert!(
            is_language_native_change(
                TestFramework::Java,
                Path::new("/repo"),
                &config,
                path,
                &test_store()
            ),
            "{path}"
        );
    }
    assert!(is_language_native_change(
        TestFramework::Java,
        Path::new("/repo"),
        &config,
        "pom.xml",
        &test_store(),
    ));
}

#[test]
fn kotlin_source_under_configured_package_is_native() {
    let mut config = NoMistakesConfig::default();
    config.tests.kotlin.packages = vec![".".to_string()];
    assert!(is_language_native_change(
        TestFramework::Kotlin,
        Path::new("/repo"),
        &config,
        "src/main/kotlin/com/example/User.kt",
        &test_store(),
    ));
    for path in [
        "src/test/kotlin/com/example/UserTest.kt",
        "app/src/test/kotlin/com/example/UserTests.kt",
        "app/src/test/kotlin/com/example/UserIT.kt",
    ] {
        assert!(
            !is_language_native_change(
                TestFramework::Kotlin,
                Path::new("/repo"),
                &config,
                path,
                &test_store()
            ),
            "{path}"
        );
    }
    for path in [
        "src/test/kotlin/com/example/Helper.kt",
        "app/src/test/kotlin/com/example/Helper.kt",
    ] {
        assert!(
            is_language_native_change(
                TestFramework::Kotlin,
                Path::new("/repo"),
                &config,
                path,
                &test_store()
            ),
            "{path}"
        );
    }
    assert!(is_language_native_change(
        TestFramework::Kotlin,
        Path::new("/repo"),
        &config,
        "build.gradle.kts",
        &test_store(),
    ));
}

#[test]
fn elixir_source_under_configured_app_is_native() {
    let mut config = NoMistakesConfig::default();
    config.tests.elixir.apps = vec![".".to_string()];
    for path in [
        "lib/my_app/user.ex",
        "test/support/data_case.ex",
        "app/test/support/helper.ex",
        "app/test/support/helper.exs",
        "test/test_helper.exs",
        "mix.exs",
    ] {
        assert!(
            is_language_native_change(
                TestFramework::Elixir,
                Path::new("/repo"),
                &config,
                path,
                &test_store()
            ),
            "{path}"
        );
    }
    for path in [
        "test/my_app/user_test.exs",
        "app/test/loaf_test.exs",
        "config/config.exs",
        "mix.lock",
    ] {
        assert!(
            !is_language_native_change(
                TestFramework::Elixir,
                Path::new("/repo"),
                &config,
                path,
                &test_store()
            ),
            "{path}"
        );
    }
}

#[test]
fn dart_source_under_configured_package_is_native() {
    let mut config = NoMistakesConfig::default();
    config.tests.dart.packages = vec![".".to_string()];
    for path in [
        "lib/user.dart",
        "test/helper.dart",
        "app/test/support/helper.dart",
        "pubspec.yaml",
    ] {
        assert!(
            is_language_native_change(
                TestFramework::Dart,
                Path::new("/repo"),
                &config,
                path,
                &test_store()
            ),
            "{path}"
        );
    }
    for path in ["test/user_test.dart", "app/test/loaf_test.dart"] {
        assert!(
            !is_language_native_change(
                TestFramework::Dart,
                Path::new("/repo"),
                &config,
                path,
                &test_store()
            ),
            "{path}"
        );
    }
}

#[test]
fn dart_runner_and_build_config_under_configured_package_is_native() {
    let mut config = NoMistakesConfig::default();
    config.tests.dart.packages = vec![".".to_string(), "app".to_string()];
    for path in [
        "dart_test.yaml",
        "build.yaml",
        "app/dart_test.yaml",
        "app/build.yaml",
    ] {
        assert!(
            is_language_native_change(
                TestFramework::Dart,
                Path::new("/repo"),
                &config,
                path,
                &test_store()
            ),
            "{path}"
        );
    }
}

#[test]
fn manifest_suffixes_match_without_relaxing_test_exclusions() {
    let mut config = NoMistakesConfig::default();
    config.tests.java.packages = vec!["app".to_string()];
    config.tests.kotlin.packages = vec!["app".to_string()];
    config.tests.rails.apps = vec!["gemfiles".to_string()];

    assert!(is_language_native_change(
        TestFramework::Java,
        Path::new("/repo"),
        &config,
        "app/publish-build.gradle",
        &test_store(),
    ));
    assert!(!is_language_native_change(
        TestFramework::Java,
        Path::new("/repo"),
        &config,
        "app/src/test/java/com/example/UserTest.java",
        &test_store(),
    ));
    assert!(is_language_native_change(
        TestFramework::Kotlin,
        Path::new("/repo"),
        &config,
        "app/publish-build.gradle",
        &test_store(),
    ));
    assert!(!is_language_native_change(
        TestFramework::Kotlin,
        Path::new("/repo"),
        &config,
        "app/src/test/kotlin/com/example/UserTest.kt",
        &test_store(),
    ));
    assert!(is_language_native_change(
        TestFramework::Rails,
        Path::new("/repo"),
        &config,
        "gemfiles/rails7.Gemfile",
        &test_store(),
    ));
    assert!(!is_language_native_change(
        TestFramework::Rails,
        Path::new("/repo"),
        &config,
        "gemfiles/spec/user_spec.rb",
        &test_store(),
    ));
    assert!(!is_language_native_change(
        TestFramework::Rails,
        Path::new("/repo"),
        &config,
        "gemfiles/test/user_test.rb",
        &test_store(),
    ));
}

#[test]
fn dart_fallback_matches_equivalent_checkout_roots() {
    use no_mistakes_core::codebase::test_discovery::{discover_tests, TestRunner};

    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/dart-runner-config-fallback/fixture");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path();
    let mut config = NoMistakesConfig::default();
    for entry in [root.to_str().unwrap(), "lib/.."] {
        config.tests.dart.packages = vec![entry.to_string()];
        let discovered = discover_tests(root, &config, TestRunner::Dart).unwrap();
        let tests = language_fallback_tests(
            TestFramework::Dart,
            root,
            &config,
            &root.join("build.yaml"),
            None,
            &discovered.tests,
            &discovered,
        );
        assert_eq!(tests, [root.join("test/value_test.dart")], "{entry}");
    }
}
