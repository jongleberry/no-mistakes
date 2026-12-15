use super::resolve::{qualified_key, resolve_relative_segments};
use super::{ImportScope, RustClientContext};
use rustc_hash::{FxHashMap, FxHashSet};
use syn::visit::{self, Visit};
use syn::{Block, ItemMod, ItemStruct, ItemUse, UseTree};

pub(super) fn collect_uses(file: &syn::File, ctx: &mut RustClientContext) {
    let mut visitor = UseCollector {
        ctx,
        mod_stack: Vec::new(),
    };
    visitor.visit_file(file);
}

pub(super) fn collect_structs(file: &syn::File, ctx: &mut RustClientContext) {
    let mut visitor = StructCollector {
        ctx,
        mod_stack: Vec::new(),
    };
    visitor.visit_file(file);
}

struct UseCollector<'a> {
    ctx: &'a mut RustClientContext,
    mod_stack: Vec<String>,
}

impl<'ast, 'a> Visit<'ast> for UseCollector<'a> {
    fn visit_block(&mut self, _: &'ast Block) {}

    fn visit_item_mod(&mut self, node: &'ast ItemMod) {
        self.mod_stack.push(node.ident.to_string());
        visit::visit_item_mod(self, node);
        self.mod_stack.pop();
    }

    fn visit_item_use(&mut self, node: &'ast ItemUse) {
        let mut scope = self
            .ctx
            .mod_scopes
            .remove(&self.mod_stack.join("::"))
            .unwrap_or_default();
        collect_use_tree(
            &node.tree,
            Vec::new(),
            &self.mod_stack,
            &mut scope,
            &self.ctx.mod_scopes,
        );
        self.ctx.mod_scopes.insert(self.mod_stack.join("::"), scope);
    }
}

struct StructCollector<'a> {
    ctx: &'a mut RustClientContext,
    mod_stack: Vec<String>,
}

impl<'ast, 'a> Visit<'ast> for StructCollector<'a> {
    fn visit_item_mod(&mut self, node: &'ast ItemMod) {
        self.mod_stack.push(node.ident.to_string());
        visit::visit_item_mod(self, node);
        self.mod_stack.pop();
    }

    fn visit_item_struct(&mut self, node: &'ast ItemStruct) {
        let ident = node.ident.to_string();
        let mod_key = self.mod_stack.join("::");
        self.ctx
            .mod_scopes
            .entry(mod_key)
            .or_default()
            .client_types
            .insert(ident.clone(), false);
        let key = qualified_key(&self.mod_stack, &ident);
        self.ctx.declared_structs.insert(key.clone());
        let mut fields = FxHashSet::default();
        for field in &node.fields {
            if let Some(field_ident) = &field.ident {
                if self
                    .ctx
                    .is_dynamo_client_type(&field.ty, &self.mod_stack, &[])
                {
                    fields.insert(field_ident.to_string());
                }
            }
        }
        if !fields.is_empty() {
            self.ctx.struct_client_fields.insert(key, fields);
        }
        visit::visit_item_struct(self, node);
    }
}

pub(in super::super) fn record_use_into_scope(
    tree: &UseTree,
    mod_stack: &[String],
    scope: &mut ImportScope,
    mod_scopes: &FxHashMap<String, ImportScope>,
) {
    collect_use_tree(tree, Vec::new(), mod_stack, scope, mod_scopes);
}

fn collect_use_tree(
    tree: &UseTree,
    mut prefix: Vec<String>,
    mod_stack: &[String],
    scope: &mut ImportScope,
    mod_scopes: &FxHashMap<String, ImportScope>,
) {
    match tree {
        UseTree::Path(p) => {
            prefix.push(p.ident.to_string());
            collect_use_tree(&p.tree, prefix, mod_stack, scope, mod_scopes);
        }
        UseTree::Name(n) => {
            let name = n.ident.to_string();
            prefix.push(name.clone());
            record_use_path(mod_stack, &prefix, &name, false, scope, mod_scopes);
        }
        UseTree::Rename(r) => {
            let orig = r.ident.to_string();
            let alias = r.rename.to_string();
            prefix.push(orig);
            record_use_path(mod_stack, &prefix, &alias, true, scope, mod_scopes);
        }
        UseTree::Glob(_) => {
            if prefix.as_slice() == ["aws_sdk_dynamodb"] {
                scope.client_types.insert("Client".to_owned(), true);
            } else if let Some(target_mod) = glob_target_mod(mod_stack, &prefix) {
                if let Some(src) = mod_scopes.get(&target_mod) {
                    for (k, v) in &src.client_types {
                        scope.client_types.insert(k.clone(), *v);
                    }
                    for (k, v) in &src.module_aliases {
                        scope.module_aliases.insert(k.clone(), *v);
                    }
                }
            }
        }
        UseTree::Group(g) => {
            for item in &g.items {
                collect_use_tree(item, prefix.clone(), mod_stack, scope, mod_scopes);
            }
        }
    }
}

fn glob_target_mod(mod_stack: &[String], prefix: &[String]) -> Option<String> {
    if prefix.is_empty() {
        return None;
    }
    resolve_relative_segments(mod_stack, prefix)
}

fn record_use_path(
    mod_stack: &[String],
    path: &[String],
    local: &str,
    is_rename: bool,
    scope: &mut ImportScope,
    mod_scopes: &FxHashMap<String, ImportScope>,
) {
    if path == ["aws_sdk_dynamodb"] {
        scope.module_aliases.insert(local.to_owned(), true);
        return;
    }
    if path.first().map(String::as_str) == Some("aws_sdk_dynamodb")
        && path.last().map(String::as_str) == Some("Client")
    {
        scope.client_types.insert(local.to_owned(), true);
        return;
    }
    if let Some((target_mod, item)) = split_parent_ref(mod_stack, path) {
        if let Some(parent_scope) = mod_scopes.get(&target_mod) {
            if parent_scope.client_types.get(item) == Some(&true) {
                scope.client_types.insert(local.to_owned(), true);
                return;
            }
            if parent_scope.module_aliases.get(item) == Some(&true) {
                scope.module_aliases.insert(local.to_owned(), true);
                return;
            }
        }
    }
    scope.client_types.insert(local.to_owned(), false);
    scope.module_aliases.insert(local.to_owned(), false);
    if path.len() >= 2 || is_rename {
        if let Some(target) = resolve_relative_segments(mod_stack, path) {
            scope.local_type_uses.insert(local.to_owned(), target);
        }
    }
}

fn split_parent_ref<'a>(mod_stack: &[String], path: &'a [String]) -> Option<(String, &'a str)> {
    let (item, prefix) = path.split_last()?;
    let target_mod = resolve_relative_segments(mod_stack, prefix)?;
    Some((target_mod, item.as_str()))
}
