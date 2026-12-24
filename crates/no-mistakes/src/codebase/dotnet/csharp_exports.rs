//! Export-visibility facts for `production-exports-only-used-by-tests`, read from the
//! syntax tree the dotnet frontend already parsed for each file.
use super::csharp_exports_walk::Walker;
use no_mistakes_csharp::ConditionalSource;
use std::collections::BTreeSet;
use tree_sitter::{Node, Tree};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CSharpVis {
    Public,
    Internal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CSharpDecl {
    pub(crate) namespace: String,
    pub(crate) name: String,
    pub(crate) line: usize,
    pub(crate) vis: CSharpVis,
    pub(crate) is_entrypoint: bool,
    /// Number of type parameters: `Cache` and `Cache<T>` are different types.
    pub(crate) arity: usize,
}

/// A name the file mentions, with the `#if` branches that must hold for the mention to compile.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct CSharpRef {
    pub(crate) name: String,
    pub(crate) arity: usize,
    pub(crate) conditions: Vec<(String, bool)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CSharpExportFacts {
    pub(crate) namespaces: BTreeSet<String>,
    pub(crate) usings: Vec<(String, bool)>,
    pub(crate) aliases: Vec<(String, String, bool)>,
    pub(crate) static_usings: Vec<String>,
    pub(crate) internals_visible_to: Vec<String>,
    pub(crate) decls: Vec<CSharpDecl>,
    pub(crate) qualified_refs: BTreeSet<CSharpRef>,
    pub(crate) bare_refs: BTreeSet<CSharpRef>,
    pub(crate) unanalyzable: Vec<(usize, String)>,
}

pub(crate) fn extract_export_facts(
    tree: &Tree,
    source: &str,
    conditional: &ConditionalSource<'_>,
) -> CSharpExportFacts {
    let mut out = CSharpExportFacts::default();
    if tree.root_node().has_error() {
        out.unanalyzable.push((
            first_tree_error_line(tree.root_node()),
            "C# syntax error prevents static proof of production consumers".to_owned(),
        ));
    }
    Walker::new(source, conditional, &mut out).walk(tree.root_node(), 0, false);
    out
}

pub(crate) fn first_tree_error_line(root: Node<'_>) -> usize {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.is_error() || node.is_missing() {
            return node.start_position().row + 1;
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.has_error() {
                stack.push(child);
            }
        }
    }
    1
}
