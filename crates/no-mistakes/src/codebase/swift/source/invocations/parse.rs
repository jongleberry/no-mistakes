use super::parse_helpers::{record_import, record_parameters, record_typealias};
use super::parse_nav::{record_property, swift_node_scope};
use super::types::SwiftFileInvocations;
use crate::codebase::lang_frontends::native_syntax_gaps::collect_tree_syntax_gaps;
use crate::fx::{fx_map, FxHashMap};
use tree_sitter::{Node, Tree};

pub(crate) fn extract_swift_invocations(
    tree: &Tree,
    source: &str,
    module: Option<&str>,
) -> SwiftFileInvocations {
    let mut out = SwiftFileInvocations::default();
    out.block_parents.push(None);
    let mut decl_scopes = fx_map();
    let extension_names =
        super::extension_names::extension_names(tree.root_node(), source, module, &mut out);
    let mut ctx = WalkCtx {
        source,
        overloaded: super::declarations::overloads(tree.root_node(), source, &extension_names),
        extension_names,
        types: Vec::new(),
        caller_scope: None,
        static_context: None,
        block_id: 0,
        in_expr_block: false,
        scope_counts: fx_map(),
        decl_scopes: &mut decl_scopes,
        out: &mut out,
    };
    ctx.walk(tree.root_node());
    super::signature::bind_closure_aliases(&mut out);
    out.syntax_gaps = collect_tree_syntax_gaps(tree.root_node(), |node| {
        swift_node_scope(node, &decl_scopes)
    });
    out
}

pub(super) struct WalkCtx<'a> {
    pub(super) source: &'a str,
    pub(super) extension_names: FxHashMap<usize, String>,
    pub(super) overloaded: crate::fx::FxHashSet<usize>,
    pub(super) types: Vec<String>,
    pub(super) caller_scope: Option<String>,
    pub(super) static_context: Option<bool>,
    pub(super) block_id: usize,
    pub(super) in_expr_block: bool,
    pub(super) scope_counts: FxHashMap<String, usize>,
    pub(super) decl_scopes: &'a mut FxHashMap<usize, String>,
    pub(super) out: &'a mut SwiftFileInvocations,
}

impl WalkCtx<'_> {
    pub(super) fn push_block(&mut self) -> usize {
        let prev = self.block_id;
        let next = self.out.block_parents.len();
        self.out.block_parents.push(Some(prev));
        self.block_id = next;
        prev
    }

    pub(super) fn current_type(&self) -> Option<String> {
        (!self.types.is_empty()).then(|| self.types.join("."))
    }

    pub(super) fn canonical_scope(&self, name: &str, is_local_fn: bool) -> String {
        let leaf = if is_local_fn {
            format!("{name}#b{}", self.block_id)
        } else {
            name.to_string()
        };
        if let Some(caller) = &self.caller_scope {
            format!("{caller}.{leaf}")
        } else {
            match self.current_type() {
                Some(ty) => format!("{ty}.{leaf}"),
                None => leaf,
            }
        }
    }

    pub(super) fn walk(&mut self, node: Node<'_>) {
        match node.kind() {
            "import_declaration" => record_import(node, self.source, self.out),
            "typealias_declaration" if node.parent().is_some_and(|p| p.kind() == "source_file") => {
            }
            "typealias_declaration" => {
                record_typealias(node, self.source, self.block_id, &mut self.out.typealiases);
            }
            "class_declaration" | "protocol_declaration" => self.walk_type_decl(node),
            "function_declaration" | "init_declaration" => self.walk_callable(node),
            "property_declaration" => {
                let is_member = self.caller_scope.is_none() && !self.types.is_empty();
                self.walk_children(node);
                record_property(
                    node,
                    self.source,
                    self.block_id,
                    is_member,
                    &mut self.out.locals,
                );
            }
            "if_statement" | "guard_statement" | "while_statement" | "for_statement"
            | "switch_entry" | "catch_block" => self.walk_expr_stmt(node),
            "function_body" | "statements" | "do_statement" => {
                let (prev, prev_in) = (
                    self.push_block(),
                    std::mem::replace(&mut self.in_expr_block, true),
                );
                self.walk_children(node);
                (self.block_id, self.in_expr_block) = (prev, prev_in);
            }
            "lambda_literal" => {
                let (prev, prev_in) = (
                    self.push_block(),
                    std::mem::replace(&mut self.in_expr_block, true),
                );
                record_parameters(node, self.source, self.block_id, &mut self.out.locals);
                self.walk_children(node);
                (self.block_id, self.in_expr_block) = (prev, prev_in);
            }
            "call_expression" => {
                self.record_call(node);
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
