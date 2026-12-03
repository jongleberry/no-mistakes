use std::sync::Arc;

use tree_sitter::{Parser, Tree};

mod directives;

pub(crate) struct DockerfileDocument {
    pub(crate) source: Arc<str>,
    pub(crate) tree: Option<Tree>,
    pub(crate) frontend: Option<(usize, String)>,
    pub(crate) unsupported_escape_line: Option<usize>,
}

impl DockerfileDocument {
    pub(crate) fn parse(source: Arc<str>) -> Self {
        let content = source.strip_prefix('\u{feff}').unwrap_or(&source);
        let frontend =
            directives::detect_frontend(content).map(|(line, image)| (line, image.into_owned()));
        let unsupported_escape_line = directives::unsupported_escape_line(content);
        let source = normalize_source(content)
            .or_else(|| (content.len() != source.len()).then(|| Arc::from(content)))
            .unwrap_or(source);
        let tree = if unsupported_escape_line.is_none() {
            let mut parser = Parser::new();
            parser
                .set_language(&no_mistakes_tree_sitter_dockerfile::LANGUAGE.into())
                .expect("vendored tree-sitter-dockerfile grammar");
            parser.parse(source.as_ref(), None)
        } else {
            None
        };
        Self {
            source,
            tree,
            frontend,
            unsupported_escape_line,
        }
    }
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
