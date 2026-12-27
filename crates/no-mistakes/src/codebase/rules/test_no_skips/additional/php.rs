use super::trees::{calls, children, field};
use super::{native, Cases};
use tree_sitter::Node;

pub(super) fn php_method(node: Node<'_>, source: &str, cases: &mut Cases, attributed: bool) {
    let name = field(node, "name", source);
    let visibility = children(node)
        .find(|n| n.kind() == "visibility_modifier")
        .map(|n| &source[n.byte_range()])
        .unwrap_or("public");
    if visibility == "private" {
        return;
    }
    if ["setUp", "setUpBeforeClass", "tearDown"]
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
