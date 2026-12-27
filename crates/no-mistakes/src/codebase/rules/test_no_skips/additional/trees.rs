use super::junit::junit;
use super::php::php_method;
use super::{native, AllowKind, Cases};
use tree_sitter::Node;

mod guards;
mod locals;
mod metadata;

pub(super) fn children(node: Node<'_>) -> impl DoubleEndedIterator<Item = Node<'_>> {
    (0..node.named_child_count()).filter_map(move |i| node.named_child(i as u32))
}

pub(super) fn field<'s>(node: Node<'_>, key: &str, source: &'s str) -> &'s str {
    node.child_by_field_name(key)
        .map_or("", |n| &source[n.byte_range()])
}

pub(super) fn collect(root: Node<'_>, source: &str, is_php: bool) -> Cases {
    let mut cases = Cases::default();
    let imports = children(root)
        .filter(|n| matches!(n.kind(), "import" | "import_declaration"))
        .map(|n| {
            source[n.byte_range()]
                .trim_start_matches("import")
                .trim()
                .trim_end_matches(';')
        })
        .collect::<Vec<_>>();
    let classes = if is_php {
        crate::codebase::lang_frontends::phpunit_classes(root, source)
    } else {
        Default::default()
    };
    let mut stack = vec![(root, false, None)];
    while let Some((node, php, rspec)) = stack.pop() {
        let mut php = php;
        let mut rspec = rspec;
        match node.kind() {
            "class_declaration" => {
                php = classes.contains(&node.start_byte());
                junit(node, source, &imports, &mut cases);
            }
            "method_declaration" if php => {
                php_method(node, source, &mut cases);
                continue;
            }
            "method_declaration" | "function_declaration" => {
                junit(node, source, &imports, &mut cases);
                continue;
            }
            "method" | "singleton_method" | "lambda" => continue,
            "call" => {
                let method = field(node, "method", source);
                let receiver = field(node, "receiver", source);
                if deferred(node, source) {
                    continue;
                }
                if matches!(method, "describe" | "context") && matches!(receiver, "RSpec" | "") {
                    rspec = Some(node.start_byte() as u32);
                    metadata::inspect(node, source, &mut cases);
                }
                if rspec.is_some()
                    && receiver.is_empty()
                    && matches!(method, "before" | "after" | "around" | "let!" | "subject!")
                {
                    if let Some(body) = node
                        .child_by_field_name("block")
                        .and_then(|n| n.child_by_field_name("body"))
                    {
                        calls(body, source, false, &mut cases);
                    }
                    continue;
                }
                if rspec.is_some()
                    && receiver.is_empty()
                    && matches!(method, "it" | "specify" | "xit" | "pending" | "skip")
                {
                    let line = node.start_position().row + 1;
                    if matches!(method, "xit" | "pending" | "skip") {
                        cases.skip(line, AllowKind::Skip, method);
                    } else {
                        metadata::inspect(node, source, &mut cases);
                    }
                    if let Some(body) = node
                        .child_by_field_name("block")
                        .and_then(|n| n.child_by_field_name("body"))
                    {
                        let title = field(node, "arguments", source).to_owned();
                        cases
                            .bodies
                            .extend(native::block_body(body, source, line, title, rspec));
                        calls(body, source, false, &mut cases);
                    }
                    continue;
                }
                // A block registered with let, subject or another helper
                // may never run. Only descend into known suite blocks.
                if rspec.is_some() && !matches!(method, "describe" | "context") {
                    continue;
                }
            }
            _ => {}
        }
        stack.extend(children(node).map(|n| (n, php, rspec)));
    }
    cases
}

fn deferred(node: Node<'_>, source: &str) -> bool {
    let constructor = matches!(
        (
            field(node, "receiver", source),
            field(node, "method", source)
        ),
        ("" | "Kernel" | "::Kernel", "proc" | "lambda") | ("Proc" | "::Proc", "new")
    );
    constructor
        && !node.parent().is_some_and(|parent| {
            parent.child_by_field_name("receiver") == Some(node)
                && field(parent, "method", source) == "call"
        })
}

pub(super) fn calls(root: Node<'_>, source: &str, php: bool, cases: &mut Cases) {
    let mut locals = std::collections::BTreeSet::new();
    let mut stack = vec![(root, false)];
    while let Some((node, guarded)) = stack.pop() {
        let method = match node.kind() {
            "member_call_expression" if php && field(node, "object", source) == "$this" => {
                field(node, "name", source)
            }
            "scoped_call_expression"
                if php && matches!(field(node, "scope", source), "self" | "static" | "parent") =>
            {
                field(node, "name", source)
            }
            "call" if !php && deferred(node, source) => continue,
            "call" if !php && field(node, "receiver", source).is_empty() => {
                field(node, "method", source)
            }
            "assignment" if !php => {
                locals.insert(field(node, "left", source));
                ""
            }
            "identifier"
                if !php
                    && matches!(&source[node.byte_range()], "skip" | "pending")
                    && !locals.contains(&source[node.byte_range()])
                    && !locals::bound(node, source)
                    && node.parent().is_some_and(|p| match p.kind() {
                        "body_statement" | "block_body" | "then" | "else" | "binary"
                        | "conditional" => true,
                        "if_modifier" | "unless_modifier" => {
                            p.child_by_field_name("body") == Some(node)
                        }
                        _ => false,
                    }) =>
            {
                &source[node.byte_range()]
            }
            "anonymous_class" | "class_declaration" | "function_declaration" if php => continue,
            "anonymous_function" | "arrow_function" | "lambda" | "method" => continue,
            _ => "",
        };
        if matches!(
            (php, method),
            (true, "markTestSkipped" | "markTestIncomplete") | (false, "skip" | "pending")
        ) {
            cases.skip(
                node.start_position().row + 1,
                if guarded {
                    AllowKind::Conditional
                } else {
                    AllowKind::Skip
                },
                method,
            );
        }
        let start = stack.len();
        stack.extend(children(node).map(|n| (n, guarded || guards::guards(node, n, source))));
        stack[start..].reverse();
    }
}
