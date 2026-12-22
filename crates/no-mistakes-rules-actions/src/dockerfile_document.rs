use std::sync::Arc;

use tree_sitter::{Node, Parser, Tree};

mod commands;
mod directives;

pub struct DockerfileDocument {
    pub source: Arc<str>,
    pub tree: Option<Tree>,
    pub syntax_error_line: Option<usize>,
    pub(crate) frontend: Option<(usize, String)>,
    pub unsupported_escape_line: Option<usize>,
}

impl DockerfileDocument {
    pub fn parse(source: Arc<str>) -> Self {
        let content = source.strip_prefix('\u{feff}').unwrap_or(&source);
        let frontend =
            directives::detect_frontend(content).map(|(line, image)| (line, image.into_owned()));
        let unsupported_escape_line = directives::unsupported_escape_line(content);
        let source = normalize_source(content)
            .or_else(|| (content.len() != source.len()).then(|| Arc::from(content)))
            .unwrap_or(source);
        let tree = if unsupported_escape_line.is_none() {
            parse_tree(source.as_ref())
        } else {
            None
        };
        let syntax_error_line = tree
            .as_ref()
            .and_then(|tree| syntax_error_line(tree.root_node(), source.as_ref()));
        Self {
            source,
            tree,
            syntax_error_line,
            frontend,
            unsupported_escape_line,
        }
    }
}

fn parse_tree(source: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_containerfile::LANGUAGE.into())
        .expect("tree-sitter-containerfile grammar");
    let tree = parser.parse(source, None)?;
    if tree.root_node().has_error() {
        if let Some(recovered) = commands::recover(source) {
            return Some(recovered);
        }
    }
    Some(tree)
}

fn syntax_error_line(root: Node<'_>, source: &str) -> Option<usize> {
    root.has_error()
        .then(|| first_error_line(root).unwrap_or(1))
        .or_else(|| {
            root.named_children(&mut root.walk())
                .find_map(|node| commands::invalid(node, source))
        })
}

fn first_error_line(mut node: Node<'_>) -> Option<usize> {
    while !node.is_error() && !node.is_missing() {
        let mut cursor = node.walk();
        node = node
            .children(&mut cursor)
            .find(|child| child.is_missing() || child.has_error())?;
    }
    Some(node.start_position().row + 1)
}

fn normalize_source(content: &str) -> Option<Arc<str>> {
    if content.contains("\r\n") {
        let mut normalized = content.replace("\r\n", "\n");
        if !normalized.ends_with('\n') {
            normalized.push('\n');
        }
        Some(normalized.into())
    } else if !content.is_empty() && !content.ends_with('\n') {
        Some(format!("{content}\n").into())
    } else {
        None
    }
}
