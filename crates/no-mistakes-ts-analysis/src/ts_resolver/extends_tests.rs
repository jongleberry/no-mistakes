use super::unit_tests::saved_resolver_fixture;
use super::*;

// ── load_tsconfig extends ────────────────────────────────────────────

#[test]
fn load_tsconfig_follows_extends_relative() {
    let dir = saved_resolver_fixture("load-tsconfig-follows-extends-relative");
    let child_p = dir.path().join("tsconfig.json");

    let tc = load_tsconfig(&child_p).unwrap();
    assert_eq!(tc.paths.len(), 1);
    assert_eq!(tc.paths[0].0, "@utils/*");
    assert_eq!(tc.paths_dir, dir.path().to_path_buf());
}

#[test]
fn load_tsconfig_follows_extends_from_subdir() {
    let root = saved_resolver_fixture("load-tsconfig-follows-extends-from-subdir");
    let sub = root.path().join("apps").join("web");
    let child_p = sub.join("tsconfig.json");

    let tc = load_tsconfig(&child_p).unwrap();
    assert_eq!(tc.dir, sub);
    assert_eq!(tc.paths_dir, root.path().to_path_buf());
    assert_eq!(tc.paths.len(), 1);
    assert_eq!(tc.paths[0].0, "@core/*");
}

#[test]
fn load_tsconfig_child_paths_override_extends() {
    let dir = saved_resolver_fixture("load-tsconfig-child-paths-override-extends");
    let child_p = dir.path().join("tsconfig.json");

    let tc = load_tsconfig(&child_p).unwrap();
    assert_eq!(tc.paths.len(), 1);
    assert_eq!(tc.paths[0].0, "@child/*");
    assert_eq!(tc.paths_dir, dir.path().to_path_buf());
}

#[test]
fn load_tsconfig_inherits_base_url_without_paths() {
    let dir = saved_resolver_fixture("load-tsconfig-inherits-base-url-without-paths");
    let child_p = dir.path().join("tsconfig.json");
    let target = dir.path().join("lib").join("thing.mts");

    let tc = load_tsconfig(&child_p).unwrap();
    assert_eq!(tc.base_url, Some(dir.path().to_path_buf()));
    assert_eq!(
        resolve_import("lib/thing", &dir.path().join("src").join("main.mts"), &tc),
        Some(target)
    );
}

#[test]
fn load_tsconfig_child_paths_override_extends_but_inherit_base_url() {
    let dir =
        saved_resolver_fixture("load-tsconfig-child-paths-override-extends-but-inherit-base-url");
    let child_p = dir.path().join("tsconfig.json");

    let tc = load_tsconfig(&child_p).unwrap();
    assert_eq!(tc.paths.len(), 1);
    assert_eq!(tc.paths[0].0, "@child/*");
    assert_eq!(tc.base_url, Some(dir.path().to_path_buf()));
}

#[test]
fn load_tsconfig_extends_missing_target_errors() {
    let dir = saved_resolver_fixture("load-tsconfig-extends-missing-target-errors");
    let child_p = dir.path().join("tsconfig.json");
    assert!(load_tsconfig(&child_p).is_err());
}

#[test]
fn load_tsconfig_extends_cycle_errors() {
    let dir = saved_resolver_fixture("load-tsconfig-extends-cycle-errors");
    let a_p = dir.path().join("a.json");
    assert!(load_tsconfig(&a_p).is_err());
}

#[test]
fn load_tsconfig_extends_npm_package_skipped_gracefully() {
    // npm-package extends cannot be resolved without node_modules; degrade to empty paths.
    let dir = saved_resolver_fixture("load-tsconfig-extends-npm-package-skipped-gracefully");
    let child_p = dir.path().join("tsconfig.json");
    let tc = load_tsconfig(&child_p).unwrap();
    assert!(tc.paths.is_empty());
}

#[test]
fn load_tsconfig_follows_extends_array() {
    let dir = saved_resolver_fixture("load-tsconfig-follows-extends-array");
    let child_p = dir.path().join("tsconfig.json");
    // TS 5.0+ array extends — rightmost entry with paths wins

    let tc = load_tsconfig(&child_p).unwrap();
    assert_eq!(tc.paths.len(), 1);
    assert_eq!(tc.paths[0].0, "@base/*");
    assert_eq!(tc.paths_dir, dir.path().to_path_buf());
}

#[test]
fn load_tsconfig_extends_array_inherits_paths_and_base_url_independently() {
    let dir = saved_resolver_fixture(
        "load-tsconfig-extends-array-inherits-paths-and-base-url-independently",
    );
    let child_p = dir.path().join("tsconfig.json");

    let tc = load_tsconfig(&child_p).unwrap();
    assert_eq!(tc.paths.len(), 1);
    assert_eq!(tc.paths[0].0, "@base/*");
    assert_eq!(tc.paths_dir, dir.path().to_path_buf());
    assert_eq!(tc.base_url, Some(dir.path().to_path_buf()));
}

#[test]
fn load_tsconfig_extends_directory_appends_tsconfig_json() {
    let dir = saved_resolver_fixture("load-tsconfig-extends-directory-appends-tsconfig-json");
    let child_p = dir.path().join("tsconfig.json");

    let tc = load_tsconfig(&child_p).unwrap();
    assert_eq!(tc.paths.len(), 1);
    assert_eq!(tc.paths[0].0, "@lib/*");
}

#[test]
fn load_tsconfig_extends_extensionless_file_appends_json() {
    let dir = saved_resolver_fixture("load-tsconfig-extends-extensionless-file-appends-json");
    let child_p = dir.path().join("tsconfig.json");

    let tc = load_tsconfig(&child_p).unwrap();
    assert_eq!(tc.paths.len(), 1);
    assert_eq!(tc.paths[0].0, "@lib/*");
}

#[test]
fn load_tsconfig_extends_reads_each_spelling_of_the_base() {
    // Both tsconfig.base.json and tsconfig.base/tsconfig.json exist. TS picks the file.
    let dir = saved_resolver_fixture("load-tsconfig-extends-dotted-stem");
    for (config, alias) in [
        ("tsconfig.json", "@lib"),
        ("array.json", "@lib"),
        ("exact-name.json", "@exact"),
    ] {
        let tc = load_tsconfig(&dir.path().join(config)).unwrap();
        let aliases: Vec<&str> = tc.paths.iter().map(|(key, _)| key.as_str()).collect();
        assert_eq!(aliases, [alias], "{config}");
    }
}

#[test]
fn load_tsconfig_extends_array_nonstring_entry_errors() {
    let dir = saved_resolver_fixture("load-tsconfig-extends-array-nonstring-entry-errors");
    let child_p = dir.path().join("tsconfig.json");
    // TypeScript rejects non-string entries in the extends array.
    assert!(load_tsconfig(&child_p).is_err());
}

#[test]
fn load_tsconfig_extends_nonstring_toplevel_errors() {
    let dir = saved_resolver_fixture("load-tsconfig-extends-nonstring-toplevel-errors");
    let child_p = dir.path().join("tsconfig.json");
    // TypeScript rejects a non-string/array extends value (e.g. a number).
    assert!(load_tsconfig(&child_p).is_err());
}

#[test]
fn resolver_caches_results_and_returns_consistent_value() {
    let dir = saved_resolver_fixture("resolver-caches-results-and-returns-consistent-value");
    let file = dir.path().join("src").join("main.mts");
    let dep = dir.path().join("src").join("dep.mts");
    let tc = TsConfig {
        dir: dir.path().to_path_buf(),
        paths: vec![],
        paths_dir: dir.path().to_path_buf(),
        base_url: None,
    };
    let resolver = ImportResolver::new(&tc);
    // First call populates the cache.
    let first = resolver.resolve("./dep.mts", &file);
    // Second call must hit the cache and return the same result.
    let second = resolver.resolve("./dep.mts", &file);
    assert_eq!(first, second);
    assert_eq!(first, Some(dep));
}

#[test]
fn load_tsconfig_expands_config_dir_in_base_url() {
    let root = saved_resolver_fixture("load-tsconfig-expands-config-dir-in-base-url");
    let web = root.path().join("apps").join("web");

    let tc = load_tsconfig(&web.join("tsconfig.json")).unwrap();
    assert_eq!(
        resolve_import("thing", &web.join("src").join("main.ts"), &tc),
        Some(web.join("src").join("thing.ts"))
    );
}
