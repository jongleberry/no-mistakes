use super::Region;
use tree_sitter::{Language, Node, Parser};

/// Comment nodes of the host grammar, plus heredoc bodies as text. Returns `None`
/// when the file does not parse cleanly.
pub(super) fn regions(source: &str, language: &Language) -> Option<Vec<Region>> {
    let mut parser = Parser::new();
    parser.set_language(language).ok()?;
    let tree = parser.parse(source, None)?;
    if no_mistakes_rule_kernel::syntax::has_syntax_error(tree.root_node()) {
        return None;
    }
    let mut found = Vec::new();
    collect(tree.root_node(), &mut found);
    found.sort_by_key(|region| {
        let (Region::Comment(range) | Region::Text { range, .. }) = region;
        range.start
    });
    Some(found)
}

fn collect(node: Node<'_>, found: &mut Vec<Region>) {
    match node.kind() {
        "comment" | "multiline_comment" => found.push(Region::Comment(node.byte_range())),
        "heredoc_body" => found.push(Region::Text {
            range: node.byte_range(),
            audited: false,
            quotes: true,
        }),
        _ => {
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                collect(child, found);
            }
        }
    }
}
