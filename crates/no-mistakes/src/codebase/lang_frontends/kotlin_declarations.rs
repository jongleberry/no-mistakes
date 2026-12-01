use super::{has_token, named_children, qualified_name, text, KotlinSymbols};
use tree_sitter::Node;

pub(super) fn declarations(root: Node<'_>, source: &str, symbols: &mut KotlinSymbols) {
    for child in named_children(root) {
        match child.kind() {
            "package_header" => {
                for namespace in named_children(child).into_iter().next().into_iter() {
                    symbols.namespace = qualified_name(namespace, source);
                }
            }
            "import" if !has_token(child, "*") => {
                let children = named_children(child);
                for (path, alias) in children.split_first().into_iter() {
                    let qualified = qualified_name(*path, source);
                    let (namespace, symbol) =
                        qualified.rsplit_once('.').unwrap_or(("", &qualified));
                    let binding = alias.first().map_or(symbol, |node| text(*node, source));
                    symbols.imports.insert(
                        binding.to_owned(),
                        (namespace.to_owned(), symbol.to_owned()),
                    );
                }
            }
            "import" => {
                for path in named_children(child).first().into_iter() {
                    symbols.star_imports.insert(qualified_name(*path, source));
                }
            }
            "function_declaration" => {
                if let Some((name, false)) = plain_function(child, source) {
                    symbols.functions.insert(name.to_owned());
                }
            }
            _ => {}
        }
    }
}

pub(super) fn binds_in_lexical_scope(node: Node<'_>, source: &str) -> bool {
    node.parent()
        .is_some_and(|parent| parent.kind() != "source_file")
        || (node.kind() == "function_declaration"
            && matches!(plain_function(node, source), Some((_, true))))
}

fn plain_function<'a>(node: Node<'_>, source: &'a str) -> Option<(&'a str, bool)> {
    node.child_by_field_name("name").and_then(|name| {
        let mut cursor = node.walk();
        let mut private = false;
        for child in node
            .children(&mut cursor)
            .take_while(|child| child.start_byte() < name.start_byte())
        {
            if child.kind() == "." {
                return None;
            }
            private |= child.kind() == "modifiers" && has_private_modifier(child, source);
        }
        Some((text(name, source), private))
    })
}

fn has_private_modifier(modifiers: Node<'_>, source: &str) -> bool {
    named_children(modifiers).into_iter().any(|modifier| {
        modifier.kind() == "visibility_modifier" && text(modifier, source) == "private"
    })
}
