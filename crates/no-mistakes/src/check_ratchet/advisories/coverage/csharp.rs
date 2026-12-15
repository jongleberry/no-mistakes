use super::declarations::DeclarationSpan;
use tree_sitter::{Node, Parser};

pub(super) fn collect(source: &str) -> Result<Vec<DeclarationSpan>, String> {
    let mut parser = Parser::new();
    let language = tree_sitter_c_sharp::LANGUAGE.into();
    parser
        .set_language(&language)
        .map_err(|_| "failed to configure C# parser for declaration scopes".to_owned())?;
    let Some(tree) = parser
        .parse(source, None)
        .filter(|tree| !tree.root_node().has_error())
    else {
        return Err("failed to parse C# source for declaration scopes".to_owned());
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
    let saved_len = scope.len();
    let mut cursor = parent.walk();
    for child in parent.named_children(&mut cursor) {
        if child.kind() == "file_scoped_namespace_declaration" {
            if let Some(name) = field_text(child, "name", source) {
                scope.push(name);
            }
            continue;
        }
        walk_node(child, source, scope, spans);
    }
    scope.truncate(saved_len);
}

fn walk_node(
    node: Node<'_>,
    source: &str,
    scope: &mut Vec<String>,
    spans: &mut Vec<DeclarationSpan>,
) {
    match node.kind() {
        "namespace_declaration"
        | "class_declaration"
        | "struct_declaration"
        | "interface_declaration"
        | "record_declaration" => {
            if let Some(name) = declaration_name(node, source) {
                scope.push(name);
                if let Some(body) = node.child_by_field_name("body") {
                    walk_children(body, source, scope, spans);
                }
                scope.pop();
            }
        }
        "method_declaration" | "local_function_statement" => {
            if let Some(name) = declaration_name(node, source) {
                let local = format!("{name}({})", parameter_types(node, source));
                record_and_descend(node, local, source, scope, spans);
            }
        }
        "constructor_declaration" => {
            if let Some(name) = declaration_name(node, source) {
                let local = format!("{name}({})", parameter_types(node, source));
                record_and_descend(node, local, source, scope, spans);
            }
        }
        "destructor_declaration" => {
            if let Some(name) = declaration_name(node, source) {
                record_and_descend(node, format!("~{name}"), source, scope, spans);
            }
        }
        "property_declaration" | "event_declaration" => {
            if let Some(name) = declaration_name(node, source) {
                record_and_descend(node, name, source, scope, spans);
            }
        }
        "indexer_declaration" => {
            let prefix = explicit_interface_prefix(node, source);
            let local = format!("{prefix}this[{}]", parameter_types(node, source));
            record_and_descend(node, local, source, scope, spans);
        }
        "accessor_declaration" => {
            if let Some(kind) = accessor_keyword(node, source) {
                record_and_descend(node, kind, source, scope, spans);
            }
        }
        "operator_declaration" | "conversion_operator_declaration" => {
            let prefix = explicit_interface_prefix(node, source);
            let op = field_text(node, "operator", source)
                .or_else(|| field_text(node, "type", source))
                .unwrap_or_else(|| "operator".to_owned());
            let local = format!("{prefix}operator {op}({})", parameter_types(node, source));
            record_and_descend(node, local, source, scope, spans);
        }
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
    let name = scoped_name(scope, &local);
    spans.push(DeclarationSpan {
        name,
        start_line: node.start_position().row + 1,
        end_line: node.end_position().row + 1,
    });
    scope.push(local);
    walk_children(node, source, scope, spans);
    scope.pop();
}

fn scoped_name(scope: &[String], local: &str) -> String {
    if scope.is_empty() {
        local.to_owned()
    } else {
        format!("{}::{local}", scope.join("::"))
    }
}

fn field_text(node: Node<'_>, field: &str, source: &str) -> Option<String> {
    let child = node.child_by_field_name(field)?;
    let text = if field == "type" {
        super::type_tokens(child, source)
    } else {
        collapse_ws(&source[child.byte_range()])
    };
    (!text.is_empty()).then_some(text)
}

fn explicit_interface_prefix(node: Node<'_>, source: &str) -> String {
    let mut cursor = node.walk();
    let prefix = node
        .named_children(&mut cursor)
        .find(|child| child.kind() == "explicit_interface_specifier")
        .map(|child| super::type_tokens(child, source))
        .unwrap_or_default();
    prefix
}

fn declaration_name(node: Node<'_>, source: &str) -> Option<String> {
    let mut name = field_text(node, "name", source)?;
    name.insert_str(0, &explicit_interface_prefix(node, source));
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "type_parameter_list" {
            let mut params = child.walk();
            let arity = child
                .named_children(&mut params)
                .filter(|item| item.kind() == "type_parameter")
                .count();
            name.push_str(&format!("`{arity}"));
        }
    }
    Some(name)
}

fn parameter_types(node: Node<'_>, source: &str) -> String {
    let Some(list) = node.child_by_field_name("parameters") else {
        return String::new();
    };
    let mut cursor = list.walk();
    list.named_children(&mut cursor)
        .filter(|child| child.kind() == "parameter")
        .filter_map(|param| field_text(param, "type", source))
        .collect::<Vec<_>>()
        .join(",")
}

fn accessor_keyword(node: Node<'_>, source: &str) -> Option<String> {
    let mut cursor = node.walk();
    let keyword = node
        .children(&mut cursor)
        .find(|child| {
            matches!(
                &source[child.byte_range()],
                "get" | "set" | "init" | "add" | "remove"
            )
        })
        .map(|child| source[child.byte_range()].to_owned());
    keyword
}

fn collapse_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
