use super::{children, DiscoveryRequest, Node, PathBuf, SourceStore, TestRunner};
use crate::codebase::testing_analysis::discovered_tests::DiscoveryProjectWarning;

pub(super) fn custom_roots(
    request: DiscoveryRequest<'_>,
    sources: &SourceStore,
    warnings: &mut Vec<DiscoveryProjectWarning>,
) -> Vec<PathBuf> {
    if request.runner != TestRunner::Php {
        return vec![];
    }
    request
        .config
        .tests
        .php
        .apps
        .iter()
        .map(|app| super::super::lang_projects::normalized_root(request.root, app))
        .filter(|dir| {
            ["phpunit.xml", "phpunit.xml.dist", "phpunit.dist.xml"]
                .iter()
                .any(|name| {
                    let path = dir.join(name);
                    request.visible_paths.contains(&path)
                        && match sources.read_path(&path) {
                            Ok(xml) => custom_suite(&xml),
                            // Without readable suite rules keep ambiguous candidates.
                            Err(error) => {
                                let file = crate::codebase::ts_source::relative_slash_path(
                                    request.root, &path,
                                );
                                let message = format!(
                                    "Cannot read PHPUnit configuration ({error}). Keeping ambiguous test candidates."
                                );
                                warnings.push(DiscoveryProjectWarning {
                                    r#type: "unreadable-phpunit-config".into(),
                                    file,
                                    message,
                                });
                                true
                            }
                        }
                })
        })
        .collect()
}

fn custom_suite(xml: &str) -> bool {
    let Ok(doc) = roxmltree::Document::parse(xml) else {
        return true;
    };
    let mut suites = doc.descendants().filter(|n| n.has_tag_name("testsuite"));
    let Some(suite) = suites.next() else {
        return true;
    };
    let mut entries = suite.children().filter(|n| n.is_element());
    let Some(entry) = entries.next() else {
        return true;
    };
    suites.next().is_some()
        || entries.next().is_some()
        || !entry.has_tag_name("directory")
        || entry.attributes().next().is_some()
        || !matches!(
            entry
                .text()
                .unwrap_or_default()
                .trim()
                .trim_end_matches('/'),
            "tests" | "./tests"
        )
}

pub(super) fn only_support(root: Node<'_>, source: &str, custom: bool) -> bool {
    let mut seen = false;
    for node in children(root) {
        match node.kind() {
            "php_tag" | "namespace_use_declaration" | "declare_statement" => {}
            "namespace_definition" if node.child_by_field_name("body").is_none() => {}
            "trait_declaration" if !custom && !seen => seen = true,
            "class_declaration" if !seen => {
                seen = true;
                if !children(node).any(|n| n.kind() == "abstract_modifier")
                    && (custom || !plain_helper(node, source))
                {
                    return false;
                }
            }
            // Top-level expressions can register Pest tests. Other declarations
            // might supply a suite in the same file.
            _ => return false,
        }
    }
    seen
}

// A base may supply inherited tests. Keep declarations with no implementation
// evidence and methods that another runner could discover by name or attribute.
fn plain_helper(class: Node<'_>, source: &str) -> bool {
    if children(class).any(|n| n.kind() == "base_clause") {
        return false;
    }
    let Some(body) = class.child_by_field_name("body") else {
        return false;
    };
    let mut helper = false;
    for item in children(body) {
        match item.kind() {
            "const_declaration" | "property_declaration" => helper = true,
            "method_declaration" => {
                let Some(name) = item.child_by_field_name("name") else {
                    return false;
                };
                let label = &source[name.byte_range()];
                if label.starts_with("test")
                    || label == "suite"
                    || children(item).any(|n| {
                        n.kind() == "attribute_list"
                            && !matches!(&source[n.byte_range()], "#[Override]" | "#[\\Override]")
                    })
                {
                    return false;
                }
                helper = true;
            }
            _ => return false,
        }
    }
    helper
}
