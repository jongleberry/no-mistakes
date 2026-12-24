use super::*;
use crate::codebase::test_discovery::targets::target_for;
use crate::codebase::test_discovery::TestRunner;
use crate::codebase::ts_resolver::TsConfig;
use crate::config::v2::schema::NoMistakesConfig;

fn command(name: &str, go_mods: &[&str], module: Option<&str>, test: &str) -> String {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    );
    let visible: Vec<_> = go_mods.iter().map(|file| root.join(file)).collect();
    let target = target_for(TestRunner::Go, module, false, None, test);
    let mut targets = BTreeMap::from([(root.join(test), BTreeSet::from([target]))]);
    let (config, tsconfig) = (NoMistakesConfig::default(), TsConfig::default());
    let request = DiscoveryRequest::new(&root, &config, TestRunner::Go, &visible, &tsconfig);
    name_module_folders(request, &mut targets);
    let target = targets.into_values().flatten().next().unwrap();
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
    assert_eq!(command("unused/a_test.go"), "go -C unused test ./.");
}
