//! A shared name alone must not link two Go packages, or two Rust crates that are
//! proven not to depend on each other.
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
        ["crates/mailer/src/smtp.rs", "crates/orders/src/config.rs"]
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
