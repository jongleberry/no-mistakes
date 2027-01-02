use super::*;
use crate::codebase::test_discovery::targets::target_for;
use crate::codebase::test_discovery::TestRunner;
use crate::codebase::ts_source::FileInventory;
use std::collections::BTreeMap;
use std::sync::Arc;

fn discovered(name: &str, go_mods: &[&str], module: Option<&str>, test: &str) -> DiscoveredTests {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    );
    let visible: Vec<_> = go_mods.iter().map(|file| root.join(file)).collect();
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&visible)));
    let target = target_for(TestRunner::Go, module, false, None, test);
    let mut discovered = DiscoveredTests {
        targets_by_path: BTreeMap::from([(root.join(test), vec![target])]),
        ..Default::default()
    };
    let go_work = read_go_work(&root, &visible, &sources);
    run_from_root(&mut discovered, &root, &visible, go_work.as_ref());
    discovered
}

fn command(name: &str, go_mods: &[&str], module: Option<&str>, test: &str) -> String {
    let discovered = discovered(name, go_mods, module, test);
    let target = discovered.targets_by_path.into_values().flatten().next();
    let target = target.unwrap();
    assert_eq!(target.config.as_deref(), module);
    [target.base_command, target.runner_args].concat().join(" ")
}

#[test]
fn the_nearest_go_mod_decides_the_folder() {
    let mods = ["go.mod", "shop/go.mod", "libs/words/go.mod"];
    for (module, test, expected) in [
        (Some("."), "a_test.go", "go test ./."),
        (Some("."), "clock/a_test.go", "go test ./clock"),
        // The config leaves the module out, or names a folder inside one.
        (Some("."), "shop/cart/a_test.go", "go -C shop test ./cart"),
        (None, "shop/cart/a_test.go", "go -C shop test ./cart"),
        (Some("clock"), "clock/x/a_test.go", "go test ./clock/x"),
        (Some("./shop/"), "shop/a_test.go", "go -C shop test ./."),
        (
            Some("libs/words"),
            "libs/words/x/a_test.go",
            "go -C libs/words test ./x",
        ),
        (
            Some("libs"),
            "libs/wordsmith/a_test.go",
            "go test ./libs/wordsmith",
        ),
    ] {
        assert_eq!(
            command("go-command-folders", &mods, module, test),
            expected,
            "{test}"
        );
    }
}

#[test]
fn the_configured_folder_decides_without_a_go_mod() {
    let command = |module| command("go-command-folders", &[], module, "shop/cart/a_test.go");
    assert_eq!(command(Some("shop")), "go -C shop test ./cart");
    assert_eq!(command(Some("other")), "go test ./shop/cart");
    assert_eq!(command(None), "go test ./shop/cart");
}

#[test]
fn a_module_in_the_root_go_work_needs_no_folder() {
    let mods = ["app/go.mod", "unused/go.mod"];
    let command = |test| command("go-context", &mods, None, test);
    assert_eq!(command("app/ink/a_test.go"), "go test ./app/ink");
    assert_eq!(command("app/a_test.go"), "go test ./app");
}

#[test]
fn a_module_that_the_root_go_work_leaves_out_gets_a_warning() {
    let mods = ["go.mod", "app/go.mod", "unused/go.mod"];
    let message = |test| {
        let warnings = discovered("go-context", &mods, None, test).command_warnings;
        warnings.into_values().next().map(|warning| warning.message)
    };
    assert_eq!(message("app/a_test.go"), None);
    assert!(message("unused/a_test.go")
        .unwrap()
        .contains("the module `unused`"));
    assert!(message("other/a_test.go")
        .unwrap()
        .contains("the module `.`"));
    let without_go_work = discovered("go-command-folders", &mods, None, "unused/a_test.go");
    assert!(without_go_work.command_warnings.is_empty());
}

#[test]
fn an_unreadable_go_work_is_reported_and_an_absent_one_is_not() {
    let warning = |name| {
        let found = discovered(name, &["app/go.mod"], None, "app/cart/a_test.go");
        let target = &found.targets_by_path.values().next().unwrap()[0];
        assert_eq!(target.base_command, ["go", "-C", "app", "test"]);
        found.command_warnings.into_values().next()
    };
    assert_eq!(warning("go-command-folders"), None);
    let warning = warning("go-work-invalid").unwrap();
    assert_eq!(warning.r#type, "go-work-unreadable");
    assert!(
        warning.message.contains("invalid go.work"),
        "{}",
        warning.message
    );
}

#[test]
fn a_repository_without_a_go_module_does_not_read_go_work() {
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    assert!(read_go_work(root, &[root.join("Cargo.toml")], &sources).is_none());
    assert_eq!(sources.physical_read_count(), 0);
}

#[test]
fn finish_filters_build_excluded_tests_without_a_supplied_store() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/go-build-plan/fixture"),
    );
    let kept = root.join("pkg/store/store_test.go");
    let excluded = root.join("pkg/store/integration_test.go");
    let visible = vec![root.join("go.mod"), kept.clone(), excluded.clone()];
    let mut config = crate::config::v2::schema::NoMistakesConfig::default();
    config.tests.go.build = Some(crate::config::v2::schema::GoBuild {
        goos: "linux".into(),
        goarch: "amd64".into(),
        tags: Vec::new(),
    });
    let mut found = DiscoveredTests {
        tests: vec![kept.clone(), excluded.clone()],
        targets_by_path: BTreeMap::from([
            (
                kept.clone(),
                vec![target_for(
                    TestRunner::Go,
                    Some("."),
                    false,
                    None,
                    "pkg/store/store_test.go",
                )],
            ),
            (
                excluded,
                vec![target_for(
                    TestRunner::Go,
                    Some("."),
                    false,
                    None,
                    "pkg/store/integration_test.go",
                )],
            ),
        ]),
        ..Default::default()
    };
    finish(&mut found, &root, &config, &visible, None, None);
    assert_eq!(found.tests, vec![kept.clone()]);
    assert!(found.targets_by_path.contains_key(&kept));
    assert_eq!(found.targets_by_path.len(), 1);
}
