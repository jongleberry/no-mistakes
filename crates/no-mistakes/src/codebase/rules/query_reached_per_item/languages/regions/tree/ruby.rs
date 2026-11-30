use super::{text, Node};
use std::collections::HashMap;
use std::sync::LazyLock;
use tree_sitter::{Query, QueryCursor, StreamingIterator};

pub(super) type Locals<'a> = HashMap<(usize, &'a str), usize>;

static DEFINITIONS: LazyLock<Option<(Query, u32)>> = LazyLock::new(|| {
    let query = format!(
        "{}\n(for pattern: (identifier) @local.definition)",
        tree_sitter_ruby::LOCALS_QUERY
    );
    Query::new(&tree_sitter_ruby::LANGUAGE.into(), &query)
        .ok()
        .and_then(|query| {
            query
                .capture_index_for_name("local.definition")
                .map(|index| (query, index))
        })
});

pub(super) fn locals<'a>(extension: &str, root: Node<'_>, source: &'a str) -> Locals<'a> {
    let mut locals = Locals::new();
    DEFINITIONS
        .iter()
        .filter(|_| extension == "rb")
        .for_each(|(query, definition)| {
            let mut cursor = QueryCursor::new();
            let mut captures = cursor.captures(query, root, source.as_bytes());
            while let Some((matched, index)) = captures.next() {
                let capture = matched.captures()[*index];
                if capture.index != *definition {
                    continue;
                }
                let node = capture.node;
                let scope = owner(node);
                let start = node.start_byte();
                locals
                    .entry((scope.id(), text(node, source)))
                    .and_modify(|previous| *previous = (*previous).min(start))
                    .or_insert(start);
            }
        });
    locals
}

pub(super) fn possible_bare_call(node: Node<'_>, source: &str, locals: &Locals<'_>) -> bool {
    let candidate = node.parent().is_some_and(|parent| {
        node.kind() == "identifier"
            && !super::calls::is_callee_name(node)
            && parent.child_by_field_name("receiver") != Some(node)
            && super::syntax::function_name(parent) != Some(node)
            && !matches!(parent.kind(), "alias" | "undef")
    });
    if !candidate {
        return false;
    }
    let name = text(node, source);
    let mut scope = owner(node);
    loop {
        if locals
            .get(&(scope.id(), name))
            .is_some_and(|start| *start <= node.start_byte())
        {
            return false;
        }
        if !matches!(scope.kind(), "block" | "do_block" | "lambda") {
            return true;
        }
        scope = owner(scope);
    }
}

fn owner(mut node: Node<'_>) -> Node<'_> {
    while let Some(parent) = node.parent() {
        node = parent;
        if matches!(
            node.kind(),
            "method"
                | "singleton_method"
                | "lambda"
                | "block"
                | "do_block"
                | "class"
                | "module"
                | "singleton_class"
        ) {
            break;
        }
    }
    node
}
