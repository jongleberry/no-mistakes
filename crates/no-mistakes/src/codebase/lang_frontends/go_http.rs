use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use tree_sitter::{Parser, Tree};

#[path = "go_http/calls.rs"]
mod calls;
#[path = "go_http/calls_verb.rs"]
mod calls_verb;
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
#[path = "go_http/mount_call.rs"]
mod mount_call;
#[path = "go_http/mounted.rs"]
mod mounted;
#[path = "go_http/mounted_scope.rs"]
mod mounted_scope;
#[path = "go_http/returns.rs"]
mod returns;
#[path = "go_http/route_calls.rs"]
mod route_calls;
#[path = "go_http/route_chain.rs"]
mod route_chain;
#[path = "go_http/route_emit.rs"]
mod route_emit;
#[path = "go_http/state.rs"]
mod state;
#[path = "go_http/walk.rs"]
mod walk;

pub(crate) use link::{link_cross_file, GoFileHttpSummary};

pub(super) fn is_http_pattern(raw: &str) -> bool {
    env::parse_go_pattern(raw).is_some()
}

pub(super) fn extract_with_summary(
    tree: &Tree,
    source: &str,
) -> (Vec<NativeRouteFact>, GoFileHttpSummary) {
    let (mut routes, summary) = walk::extract_with_summary(tree, source);
    routes.sort();
    routes.dedup();
    (routes, summary)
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
