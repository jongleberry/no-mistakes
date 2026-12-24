use super::declarations::DeclarationSpan;
use tree_sitter::{Node, Parser};

pub(super) fn collect(source: &str) -> Result<Vec<DeclarationSpan>, String> {
    let mut parser = Parser::new();
    let language = tree_sitter_swift::LANGUAGE.into();
    parser
        .set_language(&language)
        .map_err(|_| "failed to configure Swift parser for declaration scopes".to_owned())?;
    let Some(tree) = parser
        .parse(source, None)
        .filter(|tree| !no_mistakes_rule_kernel::syntax::has_syntax_error(tree.root_node()))
    else {
        return Err("failed to parse Swift source for declaration scopes".to_owned());
    };
    let mut scope = Vec::new();
    let mut spans = Vec::new();
    walk_children(tree.root_node(), source, &mut scope, &mut spans);
    Ok(spans)
}

fn walk_children(
    parent: Node<'_>,
    source: &str,
    scope: &mut Vec<String>,
    spans: &mut Vec<DeclarationSpan>,
) {
    let mut cursor = parent.walk();
    for child in parent.named_children(&mut cursor) {
        walk_node(child, source, scope, spans);
    }
}

fn walk_node(
    node: Node<'_>,
    source: &str,
    scope: &mut Vec<String>,
    spans: &mut Vec<DeclarationSpan>,
) {
    match node.kind() {
        "class_declaration" | "protocol_declaration" => {
            if let Some(name) = field_text(node, "name", source) {
                scope.push(name);
                walk_children(node, source, scope, spans);
                scope.pop();
            }
        }
        "function_declaration" => {
            if let Some(name) = field_text(node, "name", source) {
                let local = format!("{name}({})", parameter_signature(node, source));
                record_and_descend(node, local, source, scope, spans);
            }
        }
        "init_declaration" => {
            let local = format!("init({})", parameter_signature(node, source));
            record_and_descend(node, local, source, scope, spans);
        }
        "deinit_declaration" => {
            record_and_descend(node, "deinit".to_owned(), source, scope, spans);
        }
        "property_declaration" => {
            if let Some(name) = field_text(node, "name", source) {
                record_and_descend(node, name, source, scope, spans);
            }
        }
        "subscript_declaration" => {
            let local = format!("subscript({})", parameter_signature(node, source));
            record_and_descend(node, local, source, scope, spans);
        }
        "computed_getter" => record_and_descend(node, "get".to_owned(), source, scope, spans),
        "computed_setter" => record_and_descend(node, "set".to_owned(), source, scope, spans),
        "willset_clause" => record_and_descend(node, "willSet".to_owned(), source, scope, spans),
        "didset_clause" => record_and_descend(node, "didSet".to_owned(), source, scope, spans),
        _ => walk_children(node, source, scope, spans),
    }
}

fn record_and_descend(
    node: Node<'_>,
    local: String,
    source: &str,
    scope: &mut Vec<String>,
    spans: &mut Vec<DeclarationSpan>,
) {
    let name = if scope.is_empty() {
        local.clone()
    } else {
        format!("{}::{local}", scope.join("::"))
    };
    spans.push(DeclarationSpan {
        name,
        start_line: node.start_position().row + 1,
        end_line: node.end_position().row + 1,
    });
    scope.push(local);
    walk_children(node, source, scope, spans);
    scope.pop();
}

fn field_text(node: Node<'_>, field: &str, source: &str) -> Option<String> {
    let child = node.child_by_field_name(field)?;
    let text = child_text(child, source);
    (!text.is_empty()).then_some(text)
}

fn parameter_signature(node: Node<'_>, source: &str) -> String {
    let mut cursor = node.walk();
    let mut labels = Vec::new();
    for child in node.named_children(&mut cursor) {
        if child.kind() != "parameter" {
            continue;
        }
        let label = child
            .child_by_field_name("external_name")
            .or_else(|| child.child_by_field_name("name"))
            .map(|item| child_text(item, source))
            .unwrap_or_else(|| "_".to_owned());
        // The grammar can expose the type under the name field as well.
        // The colon separates both labels from modifiers, type and variadic marker.
        let mut fields = child.walk();
        let ty = child
            .children(&mut fields)
            .skip_while(|part| part.kind() != ":")
            .skip(1)
            .filter(|part| !part.is_extra())
            .map(|part| super::type_tokens(part, source))
            .collect::<Vec<_>>()
            .join(" ");
        labels.push(format!("{label}:{ty}"));
    }
    labels.join(",")
}

fn child_text(node: Node<'_>, source: &str) -> String {
    source[node.byte_range()]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
