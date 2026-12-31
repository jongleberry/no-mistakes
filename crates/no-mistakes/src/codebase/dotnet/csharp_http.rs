use crate::codebase::lang_frontends::NativeRouteFact;
use tree_sitter::{Parser, Tree};

mod attributes;
mod helpers;
mod minimal;
mod minimal_env;
mod minimal_eval;

pub(crate) fn may_have_route_facts(source: &str) -> bool {
    [
        "MapGet",
        "MapPost",
        "MapPut",
        "MapPatch",
        "MapDelete",
        "HttpGet",
        "HttpPost",
        "HttpPut",
        "HttpPatch",
        "HttpDelete",
    ]
    .iter()
    .any(|needle| source.contains(needle))
}

pub(crate) fn extract_http_route_facts_from_tree(
    tree: &Tree,
    source: &str,
) -> Vec<NativeRouteFact> {
    if !may_have_route_facts(source) {
        return Vec::new();
    }
    let mut routes = minimal::extract(tree, source);
    routes.extend(attributes::extract(tree, source));
    routes.sort();
    routes.dedup();
    routes
}

#[doc(hidden)]
pub fn parse_csharp(source: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_c_sharp::LANGUAGE.into())
        .expect("compatible C# grammar");
    parser.parse(source, None)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "csharp_http_tests.rs"]
mod tests;
