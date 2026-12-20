use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use tree_sitter::{Parser, Tree};

#[path = "go_http/calls.rs"]
mod calls;
#[path = "go_http/constructors.rs"]
mod constructors;
#[path = "go_http/env.rs"]
mod env;
#[path = "go_http/fields.rs"]
mod fields;
#[path = "go_http/mount.rs"]
mod mount;
#[path = "go_http/walk.rs"]
mod walk;

pub(super) fn extract_from_tree(tree: &Tree, source: &str) -> Vec<NativeRouteFact> {
    let mut routes = walk::extract(tree, source);
    routes.sort();
    routes.dedup();
    routes
}

pub(super) fn parse_go(source: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_go::LANGUAGE.into())
        .expect("compatible Go grammar");
    parser.parse(source, None)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "go_http_tests.rs"]
mod tests;
