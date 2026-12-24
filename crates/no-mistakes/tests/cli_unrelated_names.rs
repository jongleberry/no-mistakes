//! A shared name alone must not link two Go packages, two Dart files that do not
//! import each other, or two Rust crates that are proven not to depend on each other.
use crate::common::{fixture, run, stdout};
use std::path::Path;

fn query(root: &Path, args: &[&str]) -> String {
    let mut full = args.to_vec();
    full.extend(["--root", root.to_str().unwrap()]);
    let output = run(&full);
    assert!(output.status.code().is_some_and(|code| code < 2));
    stdout(&output)
}

fn direct(root: &Path, command: &str, file: &str) -> Vec<String> {
    query(root, &[command, file, "--depth", "1", "--format", "paths"])
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn rust_names_reach_other_crates_only_through_declared_dependencies() {
    let root = fixture("unrelated-names-rust");
    assert_eq!(
        direct(&root, "dependencies", "crates/orders/src/run.rs"),
        ["crates/orders/src/config.rs"]
    );
    assert_eq!(
        direct(&root, "dependencies", "crates/orders/src/receipt.rs"),
        [
            "crates/orders/src/cart.rs",
            "crates/orders/src/lib.rs",
            "crates/orders/src/store.rs"
        ]
    );
    // Declared, renamed and `workspace = true` dependencies, `pub use` and a glob.
    assert_eq!(
        direct(&root, "dependencies", "crates/orders/src/checkout.rs"),
        [
            "crates/audit/src/lib.rs",
            "crates/pricing/src/lib.rs",
            "crates/pricing/src/price.rs",
            "crates/shared/src/clock.rs",
            "crates/shared/src/lib.rs",
            "crates/shared/src/money.rs"
        ]
    );
    // A dev-dependency, and a method whose `impl` is in a sibling file.
    assert_eq!(
        direct(&root, "dependencies", "crates/orders/tests/flow.rs"),
        [
            "crates/orders/src/cart.rs",
            "crates/orders/src/cart_totals.rs",
            "crates/orders/src/lib.rs",
            "crates/orders/src/store.rs",
            "crates/testkit/src/lib.rs",
            "crates/testkit/src/probe/mod.rs",
            "crates/testkit/src/probe/poke.rs"
        ]
    );
    // No `Cargo.toml` covers this file, so its names still reach a crate.
    assert_eq!(
        direct(&root, "dependencies", "loose/report.rs"),
        ["crates/shared/src/money.rs"]
    );
    assert_eq!(
        direct(&root, "dependents", "crates/mailer/src/smtp.rs"),
        ["crates/mailer/src/lib.rs"]
    );
    assert_eq!(
        direct(&root, "dependents", "crates/mailer/src/store.rs"),
        ["crates/mailer/src/lib.rs"]
    );
    let check = run(&["check", "--root", root.to_str().unwrap()]);
    assert!(check.status.success(), "{}", stdout(&check));
}

#[test]
fn rust_method_names_follow_the_whole_dependency_closure() {
    let root = fixture("unrelated-names-rust");
    // Renamed, `workspace = true`, `cfg` target and transitive dependencies.
    // `mailer` has the same `widget` method and is no dependency.
    assert_eq!(
        direct(&root, "dependencies", "crates/orders/src/panel.rs"),
        [
            "crates/audit/src/ledger/mod.rs",
            "crates/audit/src/ledger/post.rs",
            "crates/base/src/gauge/level.rs",
            "crates/base/src/gauge/mod.rs",
            "crates/orders/src/lib.rs",
            "crates/platform/src/socket/mod.rs",
            "crates/platform/src/socket/open.rs",
            "crates/pricing/src/tariff/apply.rs",
            "crates/pricing/src/tariff/mod.rs",
            "crates/shared/src/lib.rs",
            "crates/shared/src/widget/mod.rs",
            "crates/shared/src/widget/render.rs"
        ]
    );
    // A build dependency.
    assert_eq!(
        direct(&root, "dependencies", "crates/orders/build.rs"),
        [
            "crates/codegen/src/mold/mod.rs",
            "crates/codegen/src/mold/press.rs"
        ]
    );
    // Through a member that is not configured.
    assert_eq!(
        direct(&root, "dependencies", "crates/gateway/src/open.rs"),
        [
            "crates/gateway/src/lib.rs",
            "crates/vault/src/safe/mod.rs",
            "crates/vault/src/safe/unlock.rs"
        ]
    );
}

#[test]
fn rust_names_still_match_where_dependencies_cannot_be_judged() {
    let root = fixture("unrelated-names-rust");
    // The file does not parse.
    assert_eq!(
        direct(&root, "dependencies", "crates/gateway/src/broken.rs"),
        [
            "crates/mailer/src/widget/mod.rs",
            "crates/mailer/src/widget/render.rs",
            "crates/shared/src/widget/mod.rs",
            "crates/shared/src/widget/render.rs"
        ]
    );
    // `mailer` compiles a file of `codegen` through `#[path]`.
    assert_eq!(
        direct(&root, "dependencies", "crates/mailer/src/wedge.rs"),
        ["crates/codegen/src/shim.rs"]
    );
    // `[patch]` and `[replace]` can redirect a dependency to another folder.
    let root = fixture("unrelated-names-rust-overrides");
    for workspace in ["patched", "replaced"] {
        let found = direct(
            &root,
            "dependencies",
            &format!("{workspace}/app/src/panel.rs"),
        );
        let other = format!("{workspace}/lookalike/src/widget/render.rs");
        assert!(found.contains(&other), "{found:?}");
    }
}

#[test]
fn rust_dependencies_that_are_not_listed_are_read_for_the_closure() {
    let root = fixture("unrelated-names-rust-unlisted");
    assert_eq!(
        direct(&root, "dependencies", "crates/orders/src/run.rs"),
        ["crates/orders/src/config.rs"]
    );
    // `shared` is not listed, and depends on `pricing`, which is.
    assert_eq!(
        direct(&root, "dependencies", "crates/orders/src/panel.rs"),
        [
            "crates/orders/src/lib.rs",
            "crates/pricing/src/tariff/apply.rs",
            "crates/pricing/src/tariff/mod.rs"
        ]
    );
    // A missing manifest, and one that does not parse.
    for app in ["missing", "unparsed"] {
        let found = direct(&root, "dependencies", &format!("broken/{app}/src/panel.rs"));
        let other = "broken/lookalike/src/widget/render.rs".to_string();
        assert!(found.contains(&other), "{found:?}");
    }
}

/// The dependencies of each file of a fixture, checked against one list.
fn assert_direct(name: &str, files: &[&str], expected: &[&str]) {
    let root = fixture(name);
    for file in files {
        assert_eq!(direct(&root, "dependencies", file), expected, "{file}");
    }
}

#[test]
fn rust_files_compiled_from_another_folder_keep_their_names() {
    let name = "unrelated-names-rust-borrowed";
    let widget = [
        "crates/app/src/widget/mod.rs",
        "crates/app/src/widget/render.rs",
    ];
    // Manifest targets and `package.build` of listed and unlisted packages,
    // `include!`, and `cfg_attr` paths.
    assert_direct(
        name,
        &[
            "crates/kit/tests/flow.rs",
            "crates/kit/tests/from_tool.rs",
            "crates/kit/tests/from_loner.rs",
            "crates/kit/gen/build.rs",
            "crates/kit/src/part.rs",
            "crates/kit/src/cond.rs",
            "crates/kit/src/by_loner.rs",
            "crates/kit/src/spaced.rs",
        ],
        &widget,
    );
    // A package inside a listed one, and a target in a package inside its own.
    assert_direct(
        name,
        &[
            "crates/kit/src/fuzzed.rs",
            "crates/kit/src/fuzz_part.rs",
            "crates/app/nested/tests/inner.rs",
        ],
        &widget,
    );
    assert_direct(
        name,
        &["crates/kit/plain/src/local.rs"],
        &["crates/kit/plain/src/lib.rs"],
    );
    // A module below a borrowed test file.
    assert_direct(
        name,
        &["crates/kit/tests/support.rs"],
        &[widget[0], widget[1], "crates/kit/tests/flow.rs"],
    );
    // Nobody else compiles the first, and nothing follows the second's path.
    assert_direct(
        name,
        &["crates/kit/tests/own.rs", "crates/kit/tests/written.rs"],
        &[],
    );
}

#[test]
fn rust_computed_includes_borrow_what_they_can_take() {
    let name = "unrelated-names-rust-include";
    let widget = ["app/src/widget/mod.rs", "app/src/widget/render.rs"];
    assert_direct(name, &["kit/src/joined.rs", "kit/src/named.rs"], &widget);
    // A file in `OUT_DIR` is not the repository's `generated.rs`.
    assert_direct(name, &["kit/src/generated.rs", "kit/src/plain.rs"], &[]);
    // No literal at all: any file may be the one.
    let opaque = "unrelated-names-rust-include-opaque";
    assert_direct(opaque, &["kit/src/any.rs"], &widget);
}

#[test]
fn rust_names_match_where_cargo_config_overrides_a_source() {
    let root = fixture("unrelated-names-rust-cargo-config");
    let found = direct(&root, "dependencies", "app/src/panel.rs");
    let other = "lookalike/src/widget/render.rs".to_string();
    assert!(found.contains(&other), "{found:?}");
}

#[test]
fn go_folders_are_imported_by_the_path_from_their_go_mod() {
    let shared = "go-module-paths-shared";
    assert_direct(
        shared,
        &["services/orders/orders.go"],
        &["services/orders/store/store.go"],
    );
    assert_direct(
        shared,
        &["services/api/handlers/handlers.go"],
        &["services/api/repo/repo.go"],
    );
    // The standard library `errors` is not the local folder.
    assert_direct(shared, &["local/use.go"], &[]);
    let users = fixture(shared);
    assert!(direct(&users, "dependents", "services/users/store/store.go").is_empty());
    assert_direct(
        "go-module-paths-own",
        &["orders/orders.go"],
        &["orders/store/store.go"],
    );
    // Without a `go.mod`, every folder that ends the import path is reached.
    assert_direct(
        "go-module-paths-none",
        &["app/main.go"],
        &["services/api/repo/repo.go", "tools/api/repo/repo.go"],
    );
    // A `go.mod` without a module line: the one above does not name the folder.
    assert_direct(
        "go-module-paths-unnamed",
        &["app/main.go"],
        &["lib/store/store.go"],
    );
}

#[test]
fn go_vendored_packages_stay_inside_their_module() {
    let root = fixture("go-vendor-per-module");
    let shared = "shared/shared.go";
    let rootdep = "vendor/example.com/rootdep/rootdep.go";
    let billing = [
        "billing/vendor/example.com/lib/lib.go",
        "billing/vendor/example.com/shared/shared.go",
        shared,
    ];
    let cases: [(&str, &[&str]); 4] = [
        ("billing/main.go", &billing),
        // A vendored package imports its neighbor in the same `vendor/`.
        (
            "billing/vendor/example.com/lib/lib.go",
            &["billing/vendor/example.com/dep/dep.go"],
        ),
        ("search/main.go", &["search/vendor/example.com/lib/lib.go"]),
        ("gateway/main.go", &[shared, rootdep]),
    ];
    for (file, expected) in cases {
        let args = ["dependencies", file, "--depth", "1", "--format", "json"];
        let report: serde_json::Value = serde_json::from_str(&query(&root, &args)).unwrap();
        let found: Vec<_> = report["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| (entry["path"].as_str().unwrap(), entry["via"].to_string()))
            .collect();
        let both = r#"["go-import","go-ref"]"#.to_string();
        let expected: Vec<_> = expected.iter().map(|path| (*path, both.clone())).collect();
        assert_eq!(found, expected, "{file}");
    }
}

#[test]
fn go_blank_imports_reach_folders_without_a_go_mod() {
    let name = "go-blank-import-folder";
    assert_direct(name, &["app/main.go"], &["store/store.go"]);
    let root = fixture(name);
    let plan = |changed: &str| {
        let args = ["tests", "plan", "go", "--changed-file", changed];
        query(&root, &[&args[..], &["--format", "paths"]].concat())
    };
    let selected = plan("store/store.go");
    assert!(selected.contains("app/main_test.go"), "{selected}");
    let other = plan("audit/audit.go");
    assert!(!other.contains("app/main_test.go"), "{other}");
}

#[test]
fn rust_symbol_queries_agree_with_the_edges() {
    let root = fixture("unrelated-names-rust");
    let sites = query(
        &root,
        &["call-sites", "crates/orders/src/store.rs", "Store"],
    );
    assert!(sites.contains("crates/orders/src/receipt.rs"), "{sites}");
    let used = query(&root, &["dead-exports", "crates/orders/src/store.rs"]);
    assert!(used.contains(r#""anyDead":false"#), "{used}");
    let unused = query(&root, &["dead-exports", "crates/mailer/src/store.rs"]);
    assert!(unused.contains(r#""anyDead":true"#), "{unused}");
}

#[test]
fn go_names_reach_only_the_imported_package() {
    let root = fixture("unrelated-names-go");
    // A package split over two files.
    assert_eq!(
        direct(&root, "dependencies", "app/orders/orders.go"),
        ["app/orders/store/cache.go", "app/orders/store/store.go"]
    );
    // A dot import, and an aliased import of another `go.work` module.
    assert_eq!(
        direct(&root, "dependencies", "app/orders/aliased.go"),
        ["app/money/money.go", "shared/clock/clock.go"]
    );
    // `go.mod` sits above the configured folder.
    assert_eq!(
        direct(&root, "dependencies", "services/api/handlers/handlers.go"),
        ["services/api/repo/repo.go"]
    );
    assert!(direct(&root, "dependents", "app/users/store/store.go").is_empty());
    let check = run(&["check", "--root", root.to_str().unwrap()]);
    assert!(check.status.success(), "{}", stdout(&check));
    let sites = query(&root, &["call-sites", "app/users/store/store.go", "Load"]);
    assert!(sites.contains(r#""callSites":[]"#), "{sites}");
}

#[test]
fn dart_names_reach_only_what_the_library_imports() {
    let name = "unrelated-names-dart";
    let money = "shared/lib/src/money.dart";
    let shared = "shared/lib/shared.dart";
    let cart = "orders/lib/cart.dart";
    let lines = "orders/lib/src/cart_lines.dart";
    let totals = "orders/lib/src/cart_totals.dart";
    // Relative, and by package name with a prefix.
    let files = ["orders/lib/pay.dart", "orders/lib/refund.dart"];
    assert_direct(name, &files, &["orders/lib/store.dart"]);
    let cases: [(&str, &[&str]); 9] = [
        // Through two exports, one of them in a cycle.
        ("orders/lib/total.dart", &[shared, money]),
        // `rounding.dart` has a `Cart` too, but `money.dart` only imports it.
        ("orders/lib/checkout.dart", &[cart, shared, money]),
        // A part sees the other parts and the imports of its library, also when
        // its `part of` gives a name.
        (lines, &[cart, totals, money]),
        (totals, &[money]),
        ("orders/lib/receipt.dart", &[cart, lines]),
        ("orders/test/pay_test.dart", &["orders/test/helpers.dart"]),
        // A `pubspec.yaml` below, and one above, the configured folder.
        (
            "apps/web/lib/main.dart",
            &["apps/kit/lib/panel.dart", "tools/lib/probe.dart"],
        ),
        // Two packages have this name: a file reaches its own.
        ("apps/demo_a/lib/main.dart", &["apps/demo_a/lib/home.dart"]),
        ("apps/demo_b/lib/home.dart", &[]),
    ];
    for (file, expected) in cases {
        assert_direct(name, &[file], expected);
    }
}

#[test]
fn dart_queries_agree_that_an_unrelated_package_is_not_used() {
    let root = fixture("unrelated-names-dart");
    for file in ["mailer/lib/store.dart", "mailer/test/helpers.dart"] {
        assert!(direct(&root, "dependents", file).is_empty(), "{file}");
    }
    let plan = |changed: &str| {
        let args = ["tests", "plan", "dart", "--changed-file", changed];
        query(&root, &[&args[..], &["--format", "paths"]].concat())
    };
    let own = plan("orders/test/helpers.dart");
    assert!(own.contains("orders/test/pay_test.dart"), "{own}");
    let other = plan("mailer/test/helpers.dart");
    assert!(!other.contains("orders/test/pay_test.dart"), "{other}");
    let check = run(&["check", "--root", root.to_str().unwrap()]);
    assert!(check.status.success(), "{}", stdout(&check));
    let sites = query(&root, &["call-sites", "mailer/lib/store.dart", "Store"]);
    assert!(sites.contains(r#""callSites":[]"#), "{sites}");
    let sites = query(&root, &["call-sites", "orders/lib/store.dart", "Store"]);
    assert!(sites.contains("orders/lib/refund.dart"), "{sites}");
    let unused = query(&root, &["dead-exports", "mailer/lib/store.dart"]);
    assert!(unused.contains(r#""anyDead":true"#), "{unused}");
}
