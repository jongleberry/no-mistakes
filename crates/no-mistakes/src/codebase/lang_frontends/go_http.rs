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
#[path = "go_http/link.rs"]
mod link;
#[path = "go_http/mount.rs"]
mod mount;
#[path = "go_http/walk.rs"]
mod walk;

pub(crate) use link::{link_cross_file, GoFileHttpSummary};

pub(super) fn extract_with_summary(
    tree: &Tree,
    source: &str,
) -> (Vec<NativeRouteFact>, GoFileHttpSummary) {
    let (mut routes, summary) = walk::extract_with_summary(tree, source);
    routes.sort();
    routes.dedup();
    (routes, summary)
}

#[cfg(test)]
pub(super) fn extract_from_tree(tree: &Tree, source: &str) -> Vec<NativeRouteFact> {
    extract_with_summary(tree, source).0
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
