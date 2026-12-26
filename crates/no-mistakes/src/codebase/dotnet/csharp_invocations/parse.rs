use super::parse_bindings::{record_foreach, record_parameters, record_variable_declaration};
use super::parse_helpers::{qualified_type_name, record_using_directive};
use super::parse_patterns::{
    disambiguate_overloads, record_designation, record_linq_ident, record_pattern_or_decl,
};
use super::parse_receiver::csharp_node_scope;
use super::types::CSharpFileInvocations;
use crate::codebase::lang_frontends::native_syntax_gaps::collect_tree_syntax_gaps;
use tree_sitter::{Node, Tree};

pub(crate) fn extract_csharp_invocations(tree: &Tree, source: &str) -> CSharpFileInvocations {
    let mut out = CSharpFileInvocations::default();
    out.block_parents.push(None);
    let mut ctx = WalkCtx {
        source,
        decl_ids: tree.root_node().has_error().then(Vec::new),
        namespaces: Vec::new(),
        types: Vec::new(),
        caller_scope: None,
        caller_decl_idx: None,
        block_id: 0,
        out: &mut out,
    };
    ctx.walk(tree.root_node());
    let ids = ctx.decl_ids;
    disambiguate_overloads(&mut out);
    if let Some(ids) = ids {
        let scopes = ids
            .into_iter()
            .zip(out.decls.iter().map(|d| d.canonical_scope.as_str()))
            .collect();
        out.syntax_gaps = collect_tree_syntax_gaps(tree.root_node(), |node| {
            csharp_node_scope(node, source, &scopes)
        });
    }
    out
}

pub(super) struct WalkCtx<'a> {
    pub(super) decl_ids: Option<Vec<usize>>,
    pub(super) source: &'a str,
    pub(super) namespaces: Vec<String>,
    pub(super) types: Vec<String>,
    pub(super) caller_scope: Option<String>,
    pub(super) caller_decl_idx: Option<usize>,
    pub(super) block_id: usize,
    pub(super) out: &'a mut CSharpFileInvocations,
}

impl WalkCtx<'_> {
    pub(super) fn push_block(&mut self) -> usize {
        let (prev, next) = (self.block_id, self.out.block_parents.len());
        self.out.block_parents.push(Some(prev));
        self.block_id = next;
        prev
    }

    pub(super) fn current_namespace(&self) -> Option<String> {
        (!self.namespaces.is_empty()).then(|| self.namespaces.join("."))
    }

    pub(super) fn current_type(&self) -> Option<String> {
        (!self.types.is_empty()).then(|| self.types.join("."))
    }

    pub(super) fn canonical_scope(&self, member: &str) -> String {
        if let Some(caller) = &self.caller_scope {
            return format!("{caller}.{member}");
        }
        self.namespaces
            .iter()
            .chain(&self.types)
            .map(String::as_str)
            .chain(std::iter::once(member))
            .collect::<Vec<_>>()
            .join(".")
    }

    fn walk(&mut self, node: Node<'_>) {
        match node.kind() {
            "using_directive" => {
                record_using_directive(node, self.source, self.current_namespace(), self.out);
            }
            "file_scoped_namespace_declaration" => {
                if let Some(ns) = node
                    .child_by_field_name("name")
                    .and_then(|n| qualified_type_name(n, self.source))
                {
                    self.namespaces.push(ns);
                }
                self.walk_children(node);
            }
            "namespace_declaration" => {
                let ns = node
                    .child_by_field_name("name")
                    .and_then(|n| qualified_type_name(n, self.source));
                if let Some(ref name) = ns {
                    self.namespaces.push(name.clone());
                }
                self.walk_children(node);
                if ns.is_some() {
                    self.namespaces.pop();
                }
            }
            "class_declaration"
            | "struct_declaration"
            | "record_declaration"
            | "interface_declaration" => self.walk_type_decl(node),
            "method_declaration" | "constructor_declaration" | "local_function_statement" => {
                self.walk_callable(node);
            }
            "property_declaration" => self.walk_property(node),
            "field_declaration" => self.walk_field(node),
            "variable_declaration" => {
                self.walk_children(node);
                record_variable_declaration(node, self.source, self.block_id, &mut self.out.locals);
            }
            "block"
            | "for_statement"
            | "foreach_statement"
            | "using_statement"
            | "fixed_statement"
            | "catch_clause"
            | "switch_expression_arm"
            | "switch_section"
            | "query_expression" => {
                let prev = self.push_block();
                if node.kind() == "foreach_statement" {
                    record_foreach(node, self.source, self.block_id, &mut self.out.locals);
                }
                self.walk_children(node);
                self.block_id = prev;
            }
            "if_statement" => {
                let prev = self.push_block();
                if let Some(cond) = node.child_by_field_name("condition") {
                    self.walk(cond);
                }
                if let Some(cons) = node.child_by_field_name("consequence") {
                    self.walk(cons);
                }
                self.block_id = prev;
                if let Some(alt) = node.child_by_field_name("alternative") {
                    self.walk(alt);
                }
            }
            "lambda_expression" | "anonymous_method_expression" => {
                let prev = self.push_block();
                record_parameters(node, self.source, self.block_id, &mut self.out.locals);
                self.walk_children(node);
                self.block_id = prev;
            }
            "catch_declaration"
            | "declaration_expression"
            | "declaration_pattern"
            | "recursive_pattern"
            | "var_pattern"
            | "list_pattern" => {
                record_pattern_or_decl(node, self.source, self.block_id, &mut self.out.locals);
                self.walk_children(node);
            }
            "parenthesized_variable_designation" | "tuple_pattern" => {
                record_designation(
                    node,
                    self.source,
                    self.block_id,
                    node.start_byte(),
                    None,
                    &mut self.out.locals,
                );
            }
            "from_clause" | "let_clause" | "join_clause" | "join_into_clause" => {
                self.walk_children(node);
                record_linq_ident(
                    node,
                    self.source,
                    self.block_id,
                    node.end_byte(),
                    &mut self.out.locals,
                );
            }
            "invocation_expression" => {
                self.record_invocation(node);
                self.walk_children(node);
            }
            "object_creation_expression" | "implicit_object_creation_expression" => {
                self.record_object_creation(node);
                self.walk_children(node);
            }
            _ => self.walk_children(node),
        }
    }

    pub(super) fn walk_children(&mut self, node: Node<'_>) {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            self.walk(child);
        }
    }
}
