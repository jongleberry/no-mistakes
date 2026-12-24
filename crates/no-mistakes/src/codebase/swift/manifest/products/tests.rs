use super::{has_unread_products, parse_manifest_products, ManifestProducts};
use crate::codebase::swift::manifest::expand_manifest;
use std::path::Path;

fn read(case: &str) -> (ManifestProducts, bool) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/swift-manifest-product-lists/fixture")
        .join(case)
        .join("Package.swift");
    let source = std::fs::read_to_string(path).expect("read manifest");
    let expanded = expand_manifest(&source);
    let products = parse_manifest_products(&expanded.tree, &expanded.text);
    let unread = has_unread_products(&expanded.tree, &expanded.text, &products);
    (products, unread)
}

#[test]
fn product_lists_that_are_not_literal_are_unread() {
    for (case, unread) in [
        ("literal", false),
        ("empty", false),
        ("absent", false),
        ("joined-targets", false),
        ("chosen-item", false),
        ("chosen-list", false),
        ("function-call", true),
        ("helper-item", true),
        ("variable-name", true),
        ("appended", true),
        ("variable-list", true),
        ("member-target", true),
        ("variable-targets", true),
        ("variable-suffix", true),
        ("filtered-targets", true),
        ("joined-target-name", true),
        ("late-list", true),
    ] {
        assert_eq!(read(case).1, unread, "{case}");
    }
}

#[test]
fn a_product_keeps_only_what_was_read() {
    for (case, products, partial) in [
        (
            "joined-targets",
            vec![("CatalogKit", vec!["Catalog", "Theme"])],
            false,
        ),
        (
            "chosen-item",
            vec![("CatalogKit", vec!["Shim", "Theme", "Catalog"])],
            false,
        ),
        (
            "chosen-list",
            vec![("CatalogKit", vec!["Catalog", "Shim", "Theme"])],
            false,
        ),
        (
            "variable-targets",
            vec![("CatalogKit", vec!["Catalog"])],
            true,
        ),
        (
            "filtered-targets",
            vec![("CatalogKit", vec!["Catalog"])],
            true,
        ),
        ("late-list", vec![("CatalogKit", vec!["Catalog"])], true),
        // The second name is longer than its first literal.
        (
            "joined-target-name",
            vec![("CatalogKit", vec!["Theme"])],
            true,
        ),
        // The package still offers it.
        ("member-target", vec![("CatalogKit", vec![])], true),
        // Not kept with a shorter name.
        ("variable-suffix", vec![], false),
    ] {
        let (read, _) = read(case);
        let names: Vec<(&str, Vec<&str>)> = read
            .targets
            .iter()
            .map(|(name, targets)| (name.as_str(), targets.iter().map(String::as_str).collect()))
            .collect();
        assert_eq!(names, products, "{case}");
        assert_eq!(!read.partial.is_empty(), partial, "{case}");
    }
}
