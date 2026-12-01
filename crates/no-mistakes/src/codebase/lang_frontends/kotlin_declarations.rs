use super::{has_token, named_children, qualified_name, text, KotlinSymbols};
use tree_sitter::Node;

pub(super) fn declarations(
    root: Node<'_>,
    source: &str,
    symbols: &mut KotlinSymbols,
) -> Option<()> {
    for child in named_children(root) {
        match child.kind() {
            "package_header" => {
                if let Some(namespace) = named_children(child).into_iter().next() {
                    symbols.namespace = qualified_name(namespace, source)?;
                }
            }
            "import" if !has_token(child, "*") => {
                let children = named_children(child);
                if let Some((path, alias)) = children.split_first() {
                    let qualified = qualified_name(*path, source)?;
                    let (namespace, symbol) =
                        qualified.rsplit_once('.').unwrap_or(("", &qualified));
                    let binding = alias
                        .first()
                        .and_then(|node| text(*node, source))
                        .unwrap_or(symbol);
                    symbols.imports.insert(
                        binding.to_owned(),
                        (namespace.to_owned(), symbol.to_owned()),
                    );
                }
            }
            "import" => {
                if let Some(path) = named_children(child).first() {
                    if let Some(namespace) = qualified_name(*path, source) {
                        symbols.star_imports.insert(namespace);
                    }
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
    Some(())
}

pub(super) fn binds_in_lexical_scope(node: Node<'_>, source: &str) -> bool {
    node.parent()
        .is_some_and(|parent| parent.kind() != "source_file")
        || (node.kind() == "function_declaration"
            && matches!(plain_function(node, source), Some((_, true))))
}

fn plain_function<'a>(node: Node<'_>, source: &'a str) -> Option<(&'a str, bool)> {
    let name = node.child_by_field_name("name")?;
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
    Some((text(name, source)?, private))
}

fn has_private_modifier(modifiers: Node<'_>, source: &str) -> bool {
    named_children(modifiers).into_iter().any(|modifier| {
        modifier.kind() == "visibility_modifier" && text(modifier, source) == Some("private")
    })
}
