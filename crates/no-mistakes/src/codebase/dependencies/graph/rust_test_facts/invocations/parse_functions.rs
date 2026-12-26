use super::parse::WalkCtx;
use super::parse_bindings::{extract_type_path, record_fn_parameters};
use super::parse_path::{clean_ident, parse_visibility_modifier};
use super::types::{RustCallableDecl, RustLocalBinding, RustLocalKind};
use tree_sitter::Node;

impl WalkCtx<'_> {
    pub(super) fn walk_function_item(&mut self, node: Node<'_>) {
        let Some(name) = node
            .child_by_field_name("name")
            .map(|n| clean_ident(&self.source[n.byte_range()]))
            .filter(|s| !s.is_empty())
        else {
            return;
        };
        let is_local_fn = self.caller_scope.is_some() || self.in_expr_block;
        let scope = self.canonical_scope(&name);
        self.decl_scopes.insert(node.id(), scope.clone());
        if is_local_fn {
            self.out.locals.push(RustLocalBinding {
                block_id: self.block_id,
                name: name.clone(),
                kind: RustLocalKind::LocalFn {
                    canonical_scope: scope.clone(),
                },
                declared_at: node.start_byte(),
            });
        }
        let owner_type = self.impl_type.clone().filter(|_| !is_local_fn);
        let mut parameters = type_parameters(node, self.source);
        let mut implemented_trait = None;
        if let Some(owner) = node
            .parent()
            .and_then(|p| p.parent())
            .filter(|p| matches!(p.kind(), "impl_item" | "trait_item"))
        {
            parameters.extend(type_parameters(owner, self.source));
            implemented_trait = owner
                .child_by_field_name("trait")
                .and_then(|ty| extract_type_path(ty, self.source))
                .and_then(|mut path| path.segments.pop());
        }
        let return_type = node
            .child_by_field_name("return_type")
            .and_then(|t| extract_type_path(t, self.source))
            .filter(|path| path.absolute || !parameters.contains(&path.segments[0]));
        self.out.decls.push(RustCallableDecl {
            mod_path: self.mod_path.clone(),
            owner_type,
            name,
            canonical_scope: scope.clone(),
            return_type,
            block_id: self.block_id,
            start_byte: node.start_byte(),
            is_local_fn,
            visibility: parse_visibility_modifier(node, self.source),
            trait_member: self.impl_is_trait && !is_local_fn,
            implemented_trait,
        });
        let (prev_caller, prev_block, prev_impl_type_is_concrete, prev_impl_is_trait) = (
            self.caller_scope.replace(scope),
            self.push_block(),
            self.impl_type_is_concrete,
            self.impl_is_trait,
        );
        let in_impl_or_trait = node.parent().is_some_and(|parent| {
            parent.kind() == "declaration_list"
                && parent.parent().is_some_and(|grandparent| {
                    matches!(grandparent.kind(), "impl_item" | "trait_item")
                })
        });
        if !in_impl_or_trait {
            self.impl_type_is_concrete = false;
            self.impl_is_trait = false;
        }
        if !parameters.is_empty() {
            self.out.type_parameters.insert(
                self.block_id,
                super::types::GenericScope {
                    module: self.mod_path.clone(),
                    names: parameters,
                },
            );
        }
        record_fn_parameters(node, self.source, self.block_id, &mut self.out.locals);
        if let Some(body) = node.child_by_field_name("body") {
            // Body imports can hide a type parameter, but cannot change the
            // type of an argument declared in the signature.
            if self.out.type_parameters.contains_key(&self.block_id) {
                self.push_block();
            }
            self.walk_children(body);
        }
        (
            self.block_id,
            self.caller_scope,
            self.impl_type_is_concrete,
            self.impl_is_trait,
        ) = (
            prev_block,
            prev_caller,
            prev_impl_type_is_concrete,
            prev_impl_is_trait,
        );
    }
}

pub(super) fn type_parameters(node: Node<'_>, source: &str) -> Vec<String> {
    let Some(params) = node.child_by_field_name("type_parameters") else {
        return Vec::new();
    };
    params
        .named_children(&mut params.walk())
        .filter(|param| param.kind() == "type_parameter")
        .filter_map(|param| param.child_by_field_name("name"))
        .map(|name| clean_ident(&source[name.byte_range()]))
        .collect()
}
