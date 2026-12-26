use super::decode_into;
use crate::download_integrity::words::tree::Walker;
use crate::download_integrity::words::Word;
use tree_sitter::Node;

pub(super) fn decode_assignment(
    walker: &mut Walker<'_>,
    node: Node<'_>,
    quoting: Option<char>,
    word: &mut Word,
    cmd_dynamic: &mut bool,
) {
    let value = node.child_by_field_name("value");
    let value_start = value.map_or(node.end_byte(), |v| v.start_byte());
    if let Some(name) = node.child_by_field_name("name") {
        word.text
            .push_str(&walker.script[node.start_byte()..name.start_byte()]);
        if name.kind() == "subscript" {
            decode_subscript(walker, name, quoting, word, cmd_dynamic);
        } else {
            word.text.push_str(&walker.script[name.byte_range()]);
        }
        word.text
            .push_str(&walker.script[name.end_byte()..value_start]);
    } else {
        word.text
            .push_str(&walker.script[node.start_byte()..value_start]);
    }
    let Some(value) = value else {
        return;
    };
    if value.kind() == "array" {
        word.text.push('(');
        let mut cursor = value.walk();
        let mut first = true;
        for child in value.named_children(&mut cursor) {
            if child.kind() == "comment" {
                continue;
            }
            if !first {
                word.text.push(' ');
            }
            first = false;
            decode_into(walker, child, quoting, word, cmd_dynamic);
        }
        word.text.push(')');
    } else {
        decode_into(walker, value, quoting, word, cmd_dynamic);
    }
}

fn decode_subscript(
    walker: &mut Walker<'_>,
    node: Node<'_>,
    quoting: Option<char>,
    word: &mut Word,
    cmd_dynamic: &mut bool,
) {
    let Some(index) = node.child_by_field_name("index") else {
        word.text.push_str(&walker.script[node.byte_range()]);
        walker.walk_nested(node);
        return;
    };
    word.text
        .push_str(&walker.script[node.start_byte()..index.start_byte()]);
    decode_into(walker, index, quoting, word, cmd_dynamic);
    word.text
        .push_str(&walker.script[index.end_byte()..node.end_byte()]);
}
