//! Export-visibility facts for `production-exports-only-used-by-tests`, read from the
//! syntax tree the dotnet frontend already parsed for each file.
use super::csharp_exports_walk::Walker;
use std::collections::BTreeSet;
use tree_sitter::{Node, Tree};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CSharpVis {
    Public,
    Internal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CSharpDecl {
    pub namespace: String,
    pub name: String,
    pub line: usize,
    pub vis: CSharpVis,
    pub is_entrypoint: bool,
    /// Number of type parameters: `Cache` and `Cache<T>` are different types.
    pub arity: usize,
}

/// A name the file mentions, with the `#if` branches that must hold for the mention to compile.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CSharpRef {
    pub name: String,
    pub arity: usize,
    pub conditions: Vec<(String, bool)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CSharpExportFacts {
    pub namespaces: BTreeSet<String>,
    pub usings: Vec<(String, bool)>,
    pub aliases: Vec<(String, String, bool)>,
    pub static_usings: Vec<String>,
    pub internals_visible_to: Vec<String>,
    pub decls: Vec<CSharpDecl>,
    pub qualified_refs: BTreeSet<CSharpRef>,
    pub bare_refs: BTreeSet<CSharpRef>,
    pub unanalyzable: Vec<(usize, String)>,
}

pub fn extract_export_facts(tree: &Tree, source: &str) -> CSharpExportFacts {
    let mut out = CSharpExportFacts::default();
    if tree.root_node().has_error() {
        out.unanalyzable.push((
            first_tree_error_line(tree.root_node()),
            "C# syntax error prevents static proof of production consumers".to_owned(),
        ));
    }
    Walker::new(source, &mut out).walk(tree.root_node(), 0, false);
    out
}

pub fn first_tree_error_line(root: Node<'_>) -> usize {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.is_error() || node.is_missing() {
            return node.start_position().row + 1;
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if no_mistakes_rule_kernel::syntax::has_syntax_error(child) {
                stack.push(child);
            }
        }
    }
    1
}
