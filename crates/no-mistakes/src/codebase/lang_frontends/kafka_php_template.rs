use tree_sitter::{Node, Parser, Tree};

pub(super) fn parse_mixed(parser: &mut Parser, source: &str, tagless: Tree) -> Tree {
    parser
        .set_language(&tree_sitter_php::LANGUAGE_PHP.into())
        .expect("compatible mixed PHP grammar");
    let mixed = parser
        .parse(source, None)
        .expect("source parse is not cancelled");
    let root = mixed.root_node();
    let mut cursor = root.walk();
    let has_tag = root
        .named_children(&mut cursor)
        .any(|node| node.kind() == "php_tag" && !php_literal_tag(tagless.root_node(), node));
    drop(cursor);
    if has_tag {
        mixed
    } else {
        tagless
    }
}

fn php_literal_tag(root: Node<'_>, tag: Node<'_>) -> bool {
    let mut ancestor = root.descendant_for_byte_range(tag.start_byte(), tag.end_byte());
    while let Some(node) = ancestor {
        if matches!(
            node.kind(),
            "string" | "encapsed_string" | "heredoc" | "nowdoc" | "comment"
        ) {
            return true;
        }
        ancestor = node.parent();
    }
    false
}
