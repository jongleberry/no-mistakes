use std::borrow::Cow;
use tree_sitter::{Node, Parser, Tree};

const PHP_PREFIX: &str = "<?php\n";

pub(super) fn parse_php<'a>(parser: &mut Parser, source: &'a str) -> (Cow<'a, str>, usize, Tree) {
    let mixed = parser
        .parse(source, None)
        .expect("source parse is not cancelled");
    let root = mixed.root_node();
    let mut cursor = root.walk();
    let tags: Vec<_> = root
        .named_children(&mut cursor)
        .filter(|node| node.kind() == "php_tag")
        .collect();
    drop(cursor);
    if tags.is_empty() {
        let prefixed = format!("{PHP_PREFIX}{source}");
        let tree = parser
            .parse(&prefixed, None)
            .expect("source parse is not cancelled");
        return (Cow::Owned(prefixed), PHP_PREFIX.len(), tree);
    }
    if tags[0].start_byte() == 0 {
        return (Cow::Borrowed(source), 0, mixed);
    }
    // A tagless PHP snippet may contain `<?php` inside a string literal or comment.
    let prefixed = format!("{PHP_PREFIX}{source}");
    let tagless = parser
        .parse(&prefixed, None)
        .expect("source parse is not cancelled");
    let has_real_tag = tags
        .iter()
        .any(|tag| !php_literal_tag(tagless.root_node(), tag, PHP_PREFIX.len()));
    if has_real_tag {
        (Cow::Borrowed(source), 0, mixed)
    } else {
        (Cow::Owned(prefixed), PHP_PREFIX.len(), tagless)
    }
}

fn php_literal_tag(root: Node<'_>, tag: &Node<'_>, offset: usize) -> bool {
    let mut ancestor =
        root.descendant_for_byte_range(tag.start_byte() + offset, tag.end_byte() + offset);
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
