//! Export-visibility facts for `production-exports-only-used-by-tests`, read from the syntax tree
//! the Swift frontend already parsed for each file.
pub(crate) mod calls;
mod helpers;
mod refs;
mod scope;

use crate::codebase::dotnet::csharp_exports::first_tree_error_line;
pub(crate) use calls::{SwiftCall, SwiftLiteral, SwiftParam};
use helpers::{
    decl_name, extract_vis, is_entrypoint, is_extension, property_name, record_import, text,
    typealias_target,
};
use scope::{collect_binders, is_label, is_scope, Scope};
use std::collections::{BTreeSet, HashSet};
use tree_sitter::{Node, Tree};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SwiftVis {
    Public,
    Package,
    Internal,
}

#[derive(Clone, Debug)]
pub(crate) struct SwiftImport {
    pub(crate) module: String,
    pub(crate) testable: bool,
    pub(crate) exported: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct SwiftDecl {
    pub(crate) name: String,
    pub(crate) line: usize,
    pub(crate) vis: SwiftVis,
    pub(crate) is_entrypoint: bool,
    /// Parameters of a function, so a call can select among same-named overloads.
    pub(crate) params: Option<Vec<SwiftParam>>,
}

#[derive(Clone, Debug)]
pub(crate) struct SwiftTypeAlias {
    pub(crate) name: String,
    pub(crate) line: usize,
    pub(crate) target: String,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct SwiftExportFacts {
    pub(crate) imports: Vec<SwiftImport>,
    pub(crate) decls: Vec<SwiftDecl>,
    pub(crate) typealiases: Vec<SwiftTypeAlias>,
    pub(crate) qualified_refs: BTreeSet<(String, String)>,
    pub(crate) bare_refs: BTreeSet<String>,
    pub(crate) calls: BTreeSet<SwiftCall>,
    pub(crate) unanalyzable: Vec<(usize, String)>,
    /// Member identifiers of qualified references: tied to their module, never bare names.
    pub(crate) qualified_members: HashSet<usize>,
}

pub(crate) fn extract_export_facts(
    tree: &Tree,
    source: &str,
    is_main_file: bool,
) -> SwiftExportFacts {
    let mut out = SwiftExportFacts::default();
    if no_mistakes_rule_kernel::syntax::has_syntax_error(tree.root_node()) {
        out.unanalyzable.push((
            first_tree_error_line(tree.root_node()),
            "Swift syntax error prevents static proof of production consumers".to_owned(),
        ));
    }
    let root = tree.root_node();
    let mut collector = Collector {
        src: source,
        out: &mut out,
        scopes: Vec::new(),
        callees: HashSet::new(),
    };
    let mut cursor = root.walk();
    for child in root.named_children(&mut cursor) {
        collector.top_level(child, is_main_file);
    }
    out
}

struct Collector<'a> {
    src: &'a str,
    out: &'a mut SwiftExportFacts,
    scopes: Vec<Scope>,
    /// Callee nodes already recorded as a call with its arguments, not as a plain reference.
    callees: HashSet<usize>,
}

impl Collector<'_> {
    fn top_level(&mut self, node: Node<'_>, is_main_file: bool) {
        let src = self.src;
        let named = match node.kind() {
            "import_declaration" => return record_import(node, src, self.out),
            "class_declaration" if is_extension(node, src) => None,
            "class_declaration"
            | "protocol_declaration"
            | "function_declaration"
            | "typealias_declaration" => decl_name(node, src),
            "property_declaration" => property_name(node, src),
            _ => None,
        };
        let Some((name, name_id, line)) = named else {
            return self.refs(node, None);
        };
        self.push_decl(node, is_main_file, name.clone(), line);
        if node.kind() == "typealias_declaration" {
            if let Some(target) = typealias_target(node, src) {
                return self
                    .out
                    .typealiases
                    .push(SwiftTypeAlias { name, line, target });
            }
        }
        self.refs(node, Some(name_id));
    }

    fn push_decl(&mut self, node: Node<'_>, is_main_file: bool, name: String, line: usize) {
        if let Some(vis) = extract_vis(node, self.src) {
            let params =
                (node.kind() == "function_declaration").then(|| calls::decl_params(node, self.src));
            self.out.decls.push(SwiftDecl {
                name,
                line,
                vis,
                is_entrypoint: is_main_file || is_entrypoint(node, self.src),
                params,
            });
        }
    }

    fn refs(&mut self, node: Node<'_>, skip_id: Option<usize>) {
        if Some(node.id()) == skip_id {
            return;
        }
        let scoped = is_scope(node.kind());
        if scoped {
            self.scopes.push(collect_binders(node, self.src));
        }
        match node.kind() {
            "call_expression" => self.call(node),
            "navigation_expression" => self.navigation(node),
            "user_type" => self.user_type(node),
            "simple_identifier" | "type_identifier" => self.identifier(node),
            _ => {}
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            self.refs(child, skip_id);
        }
        if scoped {
            self.scopes.pop();
        }
    }

    /// Whether a binding already in force at byte `at` hides `ident`.
    fn shadowed(&self, ident: &str, at: usize) -> bool {
        self.scopes.iter().any(|scope| scope.hides(ident, at))
    }

    fn identifier(&mut self, node: Node<'_>) {
        let ident = text(node, self.src).trim().trim_matches('`');
        if ident.is_empty() || self.out.qualified_members.contains(&node.id()) {
            return;
        }
        if matches!(ident, "NSClassFromString" | "NSSelectorFromString") {
            self.out.unanalyzable.push((
                node.start_position().row + 1,
                format!(
                    "dynamic runtime lookup `{ident}` prevents static proof of Swift consumers"
                ),
            ));
        }
        // A local, parameter or member binding hides a same-named export; labels name no value.
        let value = node.kind() == "simple_identifier";
        let hidden = value
            && (self.shadowed(ident, node.start_byte())
                || is_label(node)
                || self.scopes.iter().any(|scope| scope.defines(node)));
        if self.callees.contains(&node.id()) || hidden {
            return;
        }
        self.out.bare_refs.insert(ident.to_owned());
    }
}
