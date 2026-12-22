use super::parse_helpers::{
    clean_ident, extract_type_name, record_import, record_parameters, record_typealias,
    unique_local_scope,
};
use super::parse_nav::{record_property, swift_node_scope};
use super::types::{SwiftCallableDecl, SwiftFileInvocations, SwiftLocalBinding, SwiftLocalKind};
use crate::codebase::lang_frontends::native_syntax_gaps::collect_tree_syntax_gaps;
use crate::fx::{fx_map, FxHashMap};
use tree_sitter::{Node, Tree};

pub(crate) fn extract_swift_invocations(tree: &Tree, source: &str) -> SwiftFileInvocations {
    let mut out = SwiftFileInvocations::default();
    out.block_parents.push(None);
    let mut decl_scopes = fx_map();
    let mut ctx = WalkCtx {
        source,
        types: Vec::new(),
        caller_scope: None,
        block_id: 0,
        in_expr_block: false,
        local_scope_counts: fx_map(),
        decl_scopes: &mut decl_scopes,
        out: &mut out,
    };
    ctx.walk(tree.root_node());
    out.syntax_gaps = collect_tree_syntax_gaps(tree.root_node(), |node| {
        swift_node_scope(node, &decl_scopes)
    });
    out
}

pub(super) struct WalkCtx<'a> {
    pub(super) source: &'a str,
    types: Vec<String>,
    pub(super) caller_scope: Option<String>,
    pub(super) block_id: usize,
    pub(super) in_expr_block: bool,
    local_scope_counts: FxHashMap<String, usize>,
    decl_scopes: &'a mut FxHashMap<usize, String>,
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

    fn canonical_scope(&mut self, name: &str, is_local_fn: bool) -> String {
        let leaf = if is_local_fn {
            format!("{name}#b{}", self.block_id)
        } else {
            name.to_string()
        };
        let base = if let Some(caller) = &self.caller_scope {
            format!("{caller}.{leaf}")
        } else {
            match self.current_type() {
                Some(ty) => format!("{ty}.{leaf}"),
                None => leaf,
            }
        };
        if is_local_fn {
            unique_local_scope(base, &mut self.local_scope_counts)
        } else {
            base
        }
    }

    pub(super) fn walk(&mut self, node: Node<'_>) {
        match node.kind() {
            "import_declaration" => record_import(node, self.source, self.out),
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

    fn walk_type_decl(&mut self, node: Node<'_>) {
        let Some(name) = node
            .child_by_field_name("name")
            .and_then(|n| extract_type_name(n, self.source))
        else {
            return;
        };
        self.types.push(name);
        if let Some(ty) = self.current_type() {
            if self.caller_scope.is_none() {
                self.decl_scopes.insert(node.id(), ty.clone());
            }
            self.out.type_decls.push(ty);
        }
        let prev_block = self.push_block();
        self.walk_children(node);
        self.block_id = prev_block;
        self.types.pop();
    }

    fn walk_callable(&mut self, node: Node<'_>) {
        let is_init = node.kind() == "init_declaration";
        let name = if is_init {
            Some("init".to_string())
        } else {
            node.child_by_field_name("name")
                .map(|n| clean_ident(&self.source[n.byte_range()]))
                .filter(|s| !s.is_empty())
        };
        let Some(name) = name else {
            self.walk_children(node);
            return;
        };
        let is_local_fn = (self.caller_scope.is_some() || self.in_expr_block) && !is_init;
        let scope = self.canonical_scope(&name, is_local_fn);
        self.decl_scopes.insert(node.id(), scope.clone());
        if is_local_fn {
            self.out.locals.push(SwiftLocalBinding {
                block_id: self.block_id,
                name: name.clone(),
                kind: SwiftLocalKind::LocalFn {
                    canonical_scope: scope.clone(),
                },
                declared_at: node.start_byte(),
                is_member: false,
            });
        }
        self.out.decls.push(SwiftCallableDecl {
            owner_type: (!is_local_fn).then(|| self.current_type()).flatten(),
            name,
            canonical_scope: scope.clone(),
            is_init,
        });
        let (prev_caller, prev_block) = (self.caller_scope.replace(scope), self.push_block());
        record_parameters(node, self.source, self.block_id, &mut self.out.locals);
        self.walk_children(node);
        (self.block_id, self.caller_scope) = (prev_block, prev_caller);
    }
}
