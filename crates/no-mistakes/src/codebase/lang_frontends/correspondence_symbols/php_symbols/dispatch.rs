use super::{children, class_spelling, resolve_class, text};
use std::collections::BTreeMap;
use tree_sitter::Node;

mod locals;
pub(super) use locals::{local, Locals};
pub(super) type Local<'a> = (usize, &'a str);
type Imports = BTreeMap<String, String>;
const ENVELOPE: &str = "symfony.component.messenger.envelope";

pub(super) enum Message<'a> {
    Job {
        name: String,
        envelope: bool,
    },
    Variable {
        key: Local<'a>,
        pos: usize,
        needs_envelope: bool,
        wrapped: bool,
    },
    Property(Local<'a>),
    Unknown,
}

pub(super) fn message<'a>(
    node: Node<'_>,
    source: &'a str,
    namespace: &str,
    imports: &Imports,
) -> Option<Message<'a>> {
    let method = node
        .child_by_field_name("name")
        .or_else(|| node.child_by_field_name("function"))?;
    if text(method, source).rsplit('\\').next() != Some("dispatch") {
        return None;
    }
    Some(read(first(node, source)?, source, namespace, imports))
}

fn first<'t>(node: Node<'t>, source: &str) -> Option<Node<'t>> {
    let args = children(node).find(|n| n.kind() == "arguments")?;
    let arg = children(args).find(|arg| {
        arg.child_by_field_name("name")
            .is_none_or(|name| text(name, source) == "message")
    })?;
    children(arg).last()
}

pub(super) fn read<'a>(
    mut value: Node<'_>,
    source: &'a str,
    namespace: &str,
    imports: &Imports,
) -> Message<'a> {
    let mut envelope = false;
    let mut method = false;
    loop {
        match value.kind() {
            "member_access_expression" | "nullsafe_member_access_expression"
                if !method && !envelope =>
            {
                return super::events::property_key(value, source)
                    .map_or(Message::Unknown, Message::Property);
            }
            "variable_name" => {
                return Message::Variable {
                    key: local(value, source),
                    pos: value.start_byte(),
                    needs_envelope: method,
                    wrapped: envelope,
                }
            }
            "parenthesized_expression" => {
                let Some(inner) = children(value).next() else {
                    break;
                };
                value = inner;
                continue;
            }
            "member_call_expression" | "nullsafe_member_call_expression" => {
                let Some(object) = value.child_by_field_name("object") else {
                    break;
                };
                method = true;
                value = object;
                continue;
            }
            "object_creation_expression" => {
                let Some(class) = children(value)
                    .next()
                    .filter(|n| matches!(n.kind(), "name" | "qualified_name" | "relative_name"))
                else {
                    break;
                };
                let name = class_spelling(namespace, text(class, source), imports);
                if !name.eq_ignore_ascii_case(ENVELOPE) {
                    return Message::Job { name, envelope };
                }
            }
            "scoped_call_expression"
                if value
                    .child_by_field_name("name")
                    .is_some_and(|n| text(n, source).eq_ignore_ascii_case("wrap"))
                    && value.child_by_field_name("scope").is_some_and(|n| {
                        resolve_class(namespace, text(n, source), imports) == ENVELOPE
                    }) => {}
            _ => break,
        }
        envelope = true;
        method = false;
        let Some(inner) = first(value, source) else {
            break;
        };
        value = inner;
    }
    Message::Unknown
}
