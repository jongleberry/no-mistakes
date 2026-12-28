//! Parse one shell script with tree-sitter.

use tree_sitter::{Parser, Tree};

pub(super) fn tree(source: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .expect("tree-sitter-bash grammar");
    let tree = parser.parse(source, None)?;
    (!tree.root_node().has_error()).then_some(tree)
}
