use super::Dependencies;
use crate::codebase::swift::manifest::{expand_manifest, parse_local_package_bindings};
use crate::codebase::swift::source::parse_tree;
use crate::swift_api::{self, SwiftReport};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/swift-manifest-computed-names/fixture")
}

fn manifest(package: &str) -> String {
    std::fs::read_to_string(root().join(package).join("Package.swift")).expect("read manifest")
}

fn tests_of(report: &SwiftReport, folder: &str) -> Vec<String> {
    let targets = report.test_targets(&format!("{folder}/Price.swift"));
    targets.into_iter().map(|row| row.target).collect()
}

#[test]
fn a_computed_name_or_path_does_not_select_what_its_first_literal_names() {
    let report = swift_api::analyze_project(&root(), None).expect("analyze packages");
    let cases: [(&str, &[&str]); 7] = [
        ("Computed/Sources/Core", &[]),
        ("Computed/Sources/CoreUI", &[]),
        (
            "Catalog/Sources/Items",
            &["CleanOffersTests", "OffersTests"],
        ),
        // The file imports the module, and the manifest names its package.
        (
            "Catalog/Sources/ItemsUI",
            &["CleanStoreTests", "StoreTests"],
        ),
        (
            "Payments/Sources/Billing",
            &["CheckoutTests", "CleanCheckoutTests"],
        ),
        ("Modules/Sources/Colors", &[]),
        ("Modules/Colors/Sources/Colors", &["CleanThemeTests"]),
    ];
    for (folder, expected) in cases {
        let mut tests = tests_of(&report, folder);
        tests.sort();
        assert_eq!(tests, expected, "{folder}");
    }
}

#[test]
fn literals_and_constants_keep_their_dependencies() {
    let report = swift_api::analyze_project(&root(), None).expect("analyze packages");
    assert_eq!(tests_of(&report, "Clean/Sources/Core"), [""; 0]);
    assert_eq!(
        tests_of(&report, "Clean/Sources/CoreUI"),
        ["CleanAppTests", "CleanBareTests"]
    );
    assert_eq!(expand_manifest(&manifest("Clean")).gaps, []);
}

#[test]
fn each_computed_name_or_path_is_reported_with_its_line() {
    let source = manifest("Computed");
    let gaps = expand_manifest(&source).gaps;
    let found: Vec<_> = gaps
        .iter()
        .map(|gap| {
            let line = source.lines().nth(gap.line as usize - 1).expect("a line");
            let reason: Vec<_> = gap.message.split(' ').take(4).collect();
            (line.trim(), reason.join(" "))
        })
        .collect();
    let target = "Some dependencies of this";
    let expected = [
        (
            r#".package(path: "../Modules/" + folder),"#,
            "This local package is",
        ),
        (
            r#".package(name: "Pay" + suffix, path: "../Payments"),"#,
            "This local package goes",
        ),
        (
            r#".target(name: "App", dependencies: [.target(name: "Core" + suffix)]),"#,
            target,
        ),
        (
            r#".target(name: "Bare", dependencies: ["Core" + suffix, "Core\(suffix)", "Core".appending("UI")]),"#,
            target,
        ),
        (
            r#".target(name: "Store", dependencies: [.product(name: "Items" + suffix, package: "catalog")]),"#,
            target,
        ),
        (
            r#".target(name: "Offers", dependencies: [.product(name: "Items", package: "cat" + suffix)]),"#,
            target,
        ),
    ];
    let expected = expected.map(|(line, reason)| (line, reason.to_string()));
    assert_eq!(found, expected);
}

#[test]
fn a_package_path_from_constants_is_written_out() {
    let source = manifest("Clean");
    let bindings = parse_local_package_bindings(&expand_manifest(&source).text);
    let expected = [
        ("../Catalog", "catalog"),
        ("../Modules/Colors", "colors"),
        ("../Payments", "payments"),
    ];
    let expected = expected.map(|(path, name)| (path.to_string(), name.to_string()));
    assert_eq!(bindings, BTreeMap::from(expected));
}

/// What one item of a `dependencies` list gives.
fn dependencies_of(item: &str) -> Dependencies {
    let tree = parse_tree(item);
    let node = tree.root_node().named_child(0).expect("an expression");
    let mut found = Dependencies::default();
    found.read(node, item);
    found
}

#[test]
fn a_computed_product_name_keeps_its_package() {
    let cases: [(&str, &[&str]); 4] = [
        (
            r#".product(name: "Items" + suffix, package: "Catalog")"#,
            &["catalog"],
        ),
        (r#".product(name: "Items", package: "catalog")"#, &[]),
        (
            r#".product(name: "Items" + suffix, package: "cat" + suffix)"#,
            &[],
        ),
        (r#".target(name: "Items" + suffix)"#, &[]),
    ];
    for (item, packages) in cases {
        let found = dependencies_of(item);
        assert!(found.import_packages.iter().eq(packages), "{item}");
    }
}

/// Names read from one item, and whether the list has a gap.
fn read_item(item: &str) -> (Vec<String>, bool) {
    let found = dependencies_of(item);
    let target = format!(".target(name: \"App\", dependencies: [{item}])");
    let has_gap = !expand_manifest(&target).gaps.is_empty();
    (found.names, has_gap)
}

#[test]
fn only_whole_literals_name_a_dependency() {
    let cases: [(&str, &[&str], bool); 10] = [
        (r#""Core""#, &["Core"], false),
        (
            r#"edition == "Pro" ? .target(name: "Core") : .target(name: "Kit")"#,
            &["Core", "Kit"],
            false,
        ),
        (
            r#""Pro" == edition ? "Core" : "Kit""#,
            &["Core", "Kit"],
            false,
        ),
        (r#".product(name: "Kit", package: nil)"#, &["Kit"], false),
        (r#"shared("Core")"#, &["Core"], true),
        (r#""Core" as Target.Dependency"#, &["Core"], true),
        (r#"prefix + "Core""#, &[], true),
        (r#""Core" + shared("UI")"#, &[], true),
        (r#".byName(name: "Core".lowercased())"#, &[], true),
        (r#".target(name: prefix + "Kit")"#, &[], true),
    ];
    for (item, names, has_gap) in cases {
        let names = names.iter().map(|name| name.to_string()).collect();
        assert_eq!(read_item(item), (names, has_gap), "{item}");
    }
}
