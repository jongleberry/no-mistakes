use super::kafka::Topics;
use super::kafka_go_fields::{Fields, GoPackages};
use crate::codebase::ts_source::SourceStore;
use std::path::Path;
use tree_sitter::Node;

const SEGMENT: &str = "github.com/segmentio/kafka-go";
const FRANZ: &str = "github.com/twmb/franz-go/pkg/kgo";
const CONFLUENT: &str = "github.com/confluentinc/confluent-kafka-go/";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Binding {
    Struct(usize),
    Nats,
    Segment,
    Franz,
    Confluent,
    Consumer,
    Other,
    Unknown,
}

pub(super) struct Scope<'a> {
    pub fields: Option<&'a Fields>,
    pub source: &'a str,
    pub confluent: bool,
    pub bindings: Vec<(&'a str, Binding)>,
}

impl<'a> Scope<'a> {
    pub fn imports(root: Node<'_>, source: &'a str, fields: Option<&'a Fields>) -> Self {
        let mut scope = Scope {
            source,
            confluent: false,
            bindings: Vec::new(),
            fields,
        };
        let mut cursor = root.walk();
        for decl in root
            .named_children(&mut cursor)
            .filter(|n| n.kind() == "import_declaration")
        {
            let mut pending = vec![decl];
            while let Some(node) = pending.pop() {
                if node.kind() == "import_spec" {
                    scope.import(node);
                } else {
                    pending.extend(node.named_children(&mut node.walk()));
                }
            }
        }
        scope
    }

    pub fn text(&self, node: Node<'_>) -> &'a str {
        &self.source[node.byte_range()]
    }

    pub fn lookup(&self, node: Node<'_>) -> Binding {
        self.bindings
            .iter()
            .rev()
            .find(|(name, _)| *name == self.text(node))
            .map_or(Binding::Unknown, |(_, kind)| *kind)
    }

    fn import(&mut self, spec: Node<'_>) {
        let Some(path) = spec.child_by_field_name("path") else {
            return;
        };
        let path = self.text(path).trim_matches(['"', '`']);
        let (kind, default) = match path {
            "github.com/nats-io/nats.go" => (Binding::Nats, "nats"),
            SEGMENT => (Binding::Segment, "kafka"),
            FRANZ => (Binding::Franz, "kgo"),
            _ if path.strip_prefix(CONFLUENT).is_some_and(confluent_path) => {
                (Binding::Confluent, "kafka")
            }
            _ => return,
        };
        let name = spec
            .child_by_field_name("name")
            .map_or(default, |n| self.text(n));
        if !matches!(name, "_" | ".") {
            self.confluent |= kind == Binding::Confluent;
            self.bindings.push((name, kind));
        }
    }
}

fn confluent_path(rest: &str) -> bool {
    rest == "kafka"
        || rest
            .strip_prefix('v')
            .and_then(|s| s.strip_suffix("/kafka"))
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
}

// Preserve the pre-existing import-free forms without running the legacy
// string and comment scanners on ordinary Go files.
pub(super) fn legacy_candidate(source: &str) -> bool {
    [
        "Writer",
        "ProducerMessage",
        "SubscribeTopics",
        "send",
        "subscribe",
    ]
    .iter()
    .any(|token| source.contains(token))
}

pub(super) fn extend(
    path: &Path,
    sources: &SourceStore,
    source: &str,
    topics: &mut Topics,
    packages: &mut GoPackages<'_>,
) {
    // Cheap rejection before requesting a tree. A sibling may hold the client import.
    let candidate = source.contains("Subscribe");
    if !candidate
        && ![SEGMENT, FRANZ, CONFLUENT]
            .iter()
            .any(|prefix| source.contains(prefix))
    {
        return;
    }
    let Some(tree) = sources.go_tree(path, source) else {
        return;
    };
    let root = tree.root_node();
    let fields = if candidate {
        packages.fields(path, sources, root, source)
    } else {
        None
    };
    let mut scope = Scope::imports(root, source, fields);
    if scope.bindings.is_empty() && !fields.is_some_and(|f| f.confluent) {
        return;
    }
    let mut cursor = root.walk();
    let mut stack = Vec::new();
    loop {
        let node = cursor.node();
        let start = scope.bindings.len();
        super::kafka_go_consume::visit(node, &mut scope, topics);
        let scoped = matches!(
            node.kind(),
            "function_declaration"
                | "method_declaration"
                | "func_literal"
                | "block"
                | "if_statement"
                | "for_statement"
                | "expression_switch_statement"
                | "type_switch_statement"
                | "expression_case"
                | "type_case"
                | "communication_case"
                | "default_case"
        );
        stack.push(scoped.then_some(start));
        if cursor.goto_first_child() {
            continue;
        }
        loop {
            super::kafka_go_consume::finish(cursor.node(), &mut scope);
            if let Some(Some(len)) = stack.pop() {
                scope.bindings.truncate(len);
            }
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return;
            }
        }
    }
}
