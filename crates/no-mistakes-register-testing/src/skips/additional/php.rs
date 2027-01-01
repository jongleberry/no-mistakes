use super::trees::{calls, children, field};
use super::{native, Cases};
use tree_sitter::Node;

fn php_method(node: Node<'_>, source: &str, cases: &mut Cases, attributed: bool) {
    let name = field(node, "name", source);
    let visibility = children(node)
        .find(|n| n.kind() == "visibility_modifier")
        .map(|n| &source[n.byte_range()])
        .unwrap_or("public");
    if visibility == "private" {
        return;
    }
    if [
        "setUp",
        "setUpBeforeClass",
        "tearDown",
        "tearDownAfterClass",
    ]
    .iter()
    .any(|hook| name.eq_ignore_ascii_case(hook))
    {
        calls(node, source, true, cases);
        return;
    }
    if (!attributed && !name.starts_with("test")) || visibility != "public" {
        return;
    }
    let params = node
        .child_by_field_name("parameters")
        .is_some_and(|n| n.named_child_count() > 0);
    if !params {
        let suite = node.parent().map(|n| n.start_byte() as u32);
        native::push_block_body(node, source, suite, &mut cases.bodies);
    }
    calls(node, source, true, cases);
}

pub(super) fn container(
    node: Node<'_>,
    source: &str,
    bases: &super::Bases,
    file: &super::PhpFile,
    cases: &mut Cases,
) {
    let is_trait = node.kind() == "trait_declaration";
    let known = if is_trait {
        if !file
            .traits
            .get(&node.start_byte())
            .is_some_and(|name| bases.used_traits.contains(name))
        {
            return;
        }
        None
    } else {
        file.names
            .get(&node.start_byte())
            .and_then(|name| bases.is_test(name))
    };
    if known == Some(false) {
        return;
    }
    let start = cases.checkpoint();
    for method in node
        .child_by_field_name("body")
        .into_iter()
        .flat_map(children)
        .filter(|n| n.kind() == "method_declaration")
    {
        php_method(
            method,
            source,
            cases,
            file.tests.contains(&method.start_byte()),
        );
    }
    if known.is_none() {
        cases.uncertain(start, node.start_position().row + 1, is_trait);
    }
}
