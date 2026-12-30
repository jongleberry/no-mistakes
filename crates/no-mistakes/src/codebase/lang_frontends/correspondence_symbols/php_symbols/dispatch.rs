use super::{children, class_spelling, resolve_class, text};
use std::collections::BTreeMap;
use tree_sitter::Node;

type Local<'a> = (usize, &'a str);
type Imports = BTreeMap<String, String>;
const ENVELOPE: &str = "symfony.component.messenger.envelope";

pub(super) enum Message<'a> {
    Job(String),
    Variable(Local<'a>, usize),
    Unknown,
}

#[derive(Default)]
pub(super) struct Locals<'a>(BTreeMap<Local<'a>, Option<(usize, String)>>);

impl<'a> Locals<'a> {
    pub(super) fn record(
        &mut self,
        node: Node<'_>,
        source: &'a str,
        namespace: &str,
        imports: &Imports,
    ) {
        let Some(left) = node
            .child_by_field_name("left")
            .filter(|n| n.kind() == "variable_name")
        else {
            return;
        };
        let key = local(left, source);
        // The walk is not in execution order. Any second write invalidates
        // the inference, including writes seen before the initializer.
        let value = node.child_by_field_name("right").and_then(|right| {
            if node.kind() != "assignment_expression" {
                return None;
            }
            match read(right, source, namespace, imports) {
                Message::Job(name) => Some((node.end_byte(), name)),
                _ => None,
            }
        });
        self.0.entry(key).and_modify(|v| *v = None).or_insert(value);
    }

    pub(super) fn resolve(&self, message: Message<'a>) -> Option<String> {
        match message {
            Message::Job(name) => Some(name),
            Message::Variable(key, pos) => self
                .0
                .get(&key)?
                .as_ref()
                .filter(|(end, _)| *end <= pos)
                .map(|(_, name)| name.clone()),
            Message::Unknown => None,
        }
    }
}

fn local<'a>(node: Node<'_>, source: &'a str) -> Local<'a> {
    let owner = std::iter::successors(node.parent(), |n| n.parent()).find(|n| {
        matches!(
            n.kind(),
            "method_declaration" | "function_definition" | "anonymous_function" | "arrow_function"
        )
    });
    (owner.map_or(0, |n| n.id()), text(node, source))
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

fn read<'a>(
    mut value: Node<'_>,
    source: &'a str,
    namespace: &str,
    imports: &Imports,
) -> Message<'a> {
    loop {
        match value.kind() {
            "variable_name" => return Message::Variable(local(value, source), value.start_byte()),
            "member_call_expression" | "nullsafe_member_call_expression" => {
                let Some(object) = value.child_by_field_name("object") else {
                    break;
                };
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
                    return Message::Job(name);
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
        let Some(inner) = first(value, source) else {
            break;
        };
        value = inner;
    }
    Message::Unknown
}
