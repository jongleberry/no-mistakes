use super::RustClientContext;
use rustc_hash::FxHashSet;
use syn::visit::{self, Visit};
use syn::{ItemStruct, ItemUse, UseTree};

pub(super) fn collect_uses(file: &syn::File, ctx: &mut RustClientContext) {
    let mut visitor = UseCollector { ctx };
    visitor.visit_file(file);
}

pub(super) fn collect_structs(file: &syn::File, ctx: &mut RustClientContext) {
    let mut visitor = StructCollector { ctx };
    visitor.visit_file(file);
}

struct UseCollector<'a> {
    ctx: &'a mut RustClientContext,
}

impl<'ast, 'a> Visit<'ast> for UseCollector<'a> {
    fn visit_item_use(&mut self, node: &'ast ItemUse) {
        collect_use_tree(&node.tree, Vec::new(), self.ctx);
    }
}

struct StructCollector<'a> {
    ctx: &'a mut RustClientContext,
}

impl<'ast, 'a> Visit<'ast> for StructCollector<'a> {
    fn visit_item_struct(&mut self, node: &'ast ItemStruct) {
        let mut fields = FxHashSet::default();
        for field in &node.fields {
            if let Some(ident) = &field.ident {
                if self.ctx.is_dynamo_client_type(&field.ty) {
                    fields.insert(ident.to_string());
                }
            }
        }
        if !fields.is_empty() {
            self.ctx
                .struct_client_fields
                .insert(node.ident.to_string(), fields);
        }
        visit::visit_item_struct(self, node);
    }
}

fn collect_use_tree(tree: &UseTree, mut prefix: Vec<String>, ctx: &mut RustClientContext) {
    match tree {
        UseTree::Path(p) => {
            prefix.push(p.ident.to_string());
            collect_use_tree(&p.tree, prefix, ctx);
        }
        UseTree::Name(n) => {
            let name = n.ident.to_string();
            prefix.push(name.clone());
            record_use_path(&prefix, &name, ctx);
        }
        UseTree::Rename(r) => {
            let orig = r.ident.to_string();
            let alias = r.rename.to_string();
            prefix.push(orig);
            record_use_path(&prefix, &alias, ctx);
        }
        UseTree::Glob(_) => {
            if prefix.as_slice() == ["aws_sdk_dynamodb"] {
                ctx.client_type_names.insert("Client".to_owned());
            }
        }
        UseTree::Group(g) => {
            for item in &g.items {
                collect_use_tree(item, prefix.clone(), ctx);
            }
        }
    }
}

fn record_use_path(path: &[String], local: &str, ctx: &mut RustClientContext) {
    match path {
        [root] if root == "aws_sdk_dynamodb" => {
            ctx.module_aliases.insert(local.to_owned());
        }
        [root, item] if root == "aws_sdk_dynamodb" && item == "Client" => {
            ctx.client_type_names.insert(local.to_owned());
        }
        _ => {}
    }
}
