use super::products::ManifestProducts;
use crate::codebase::swift::source::parse_tree;
use crate::codebase::swift::SwiftTargetFacts;

pub(super) fn parse_manifest_targets(source: &str) -> Vec<SwiftTargetFacts> {
    super::parse_manifest_targets(&parse_tree(source), source)
}

pub(super) fn parse_manifest_products(source: &str) -> ManifestProducts {
    super::parse_manifest_products(&parse_tree(source), source)
}

pub(super) fn extract_test_target_names(package_swift: &str) -> Vec<String> {
    let mut names: Vec<String> = parse_manifest_targets(package_swift)
        .into_iter()
        .filter(|target| target.is_test)
        .map(|target| target.name)
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Whether `[item]` is a list of static bindings.
pub(super) fn is_static_item(item: &str) -> bool {
    let list = format!("[{item}]");
    super::bindings::has_static_bindings(&parse_tree(&list), &list, 0..list.len())
}
