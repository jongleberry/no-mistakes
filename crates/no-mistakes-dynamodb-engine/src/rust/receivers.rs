mod collect;
mod expr;
mod resolve;

use expr::unwrap_expr;
use resolve::{resolve_relative_segments, unwrap_wrapper_type};
use rustc_hash::{FxHashMap, FxHashSet};
use syn::{Expr, Path, Type};

#[derive(Debug, Default, Clone)]
pub(super) struct ImportScope {
    pub(super) client_types: FxHashMap<String, bool>,
    pub(super) module_aliases: FxHashMap<String, bool>,
    pub(super) local_type_uses: FxHashMap<String, String>,
}

#[derive(Debug, Default)]
pub(super) struct RustClientContext {
    pub(super) mod_scopes: FxHashMap<String, ImportScope>,
    pub(super) struct_client_fields: FxHashMap<String, FxHashSet<String>>,
    pub(super) declared_structs: FxHashSet<String>,
    pub(super) items: super::items::ModuleItems,
}

impl RustClientContext {
    pub(super) fn from_file(file: &syn::File) -> Self {
        let mut ctx = Self::default();
        collect::collect_uses(file, &mut ctx);
        collect::collect_structs(file, &mut ctx);
        ctx.items = super::items::ModuleItems::from_file(file);
        ctx
    }

    pub(super) fn record_block_use(
        &self,
        tree: &syn::UseTree,
        current_mod: &[String],
        scope: &mut ImportScope,
    ) {
        collect::record_use_into_scope(tree, current_mod, scope, &self.mod_scopes);
    }

    pub(super) fn is_client_type_name(
        &self,
        name: &str,
        current_mod: &[String],
        block_uses: &[ImportScope],
    ) -> bool {
        for scope in block_uses.iter().rev() {
            if let Some(&is_client) = scope.client_types.get(name) {
                return is_client;
            }
        }
        let mod_key = current_mod.join("::");
        self.mod_scopes
            .get(&mod_key)
            .and_then(|s| s.client_types.get(name).copied())
            .unwrap_or(false)
    }

    pub(super) fn is_module_alias(
        &self,
        name: &str,
        current_mod: &[String],
        block_uses: &[ImportScope],
    ) -> bool {
        for scope in block_uses.iter().rev() {
            if let Some(&is_alias) = scope.module_aliases.get(name) {
                return is_alias;
            }
        }
        let mod_key = current_mod.join("::");
        if let Some(&is_alias) = self
            .mod_scopes
            .get(&mod_key)
            .and_then(|s| s.module_aliases.get(name))
        {
            return is_alias;
        }
        name == "aws_sdk_dynamodb"
    }

    pub(super) fn struct_type_name(
        &self,
        mut ty: &Type,
        current_mod: &[String],
        block_uses: &[ImportScope],
    ) -> Option<String> {
        for _ in 0..8 {
            match ty {
                Type::Reference(r) => ty = &r.elem,
                Type::Paren(p) => ty = &p.elem,
                Type::Group(g) => ty = &g.elem,
                Type::Path(tp) if tp.qself.is_none() => {
                    if let Some(inner) = unwrap_wrapper_type(&tp.path) {
                        ty = inner;
                    } else {
                        return self.resolve_struct_key(&tp.path, current_mod, block_uses);
                    }
                }
                _ => return None,
            }
        }
        None
    }

    pub(super) fn struct_expr_name(
        &self,
        expr: &Expr,
        current_mod: &[String],
        block_uses: &[ImportScope],
        current_impl: Option<&str>,
        var_struct: &impl Fn(&str) -> Option<String>,
    ) -> Option<String> {
        match unwrap_expr(expr) {
            Expr::Struct(s) => self.resolve_struct_key(&s.path, current_mod, block_uses),
            Expr::Path(p) => {
                let id = p.path.get_ident()?;
                let name = id.to_string();
                if name == "self" {
                    current_impl
                        .filter(|ty| self.struct_client_fields.contains_key(*ty))
                        .map(str::to_owned)
                } else {
                    var_struct(&name)
                }
            }
            _ => None,
        }
    }

    pub(super) fn is_dynamo_client_type(
        &self,
        mut ty: &Type,
        current_mod: &[String],
        block_uses: &[ImportScope],
    ) -> bool {
        for _ in 0..8 {
            match ty {
                Type::Reference(r) => ty = &r.elem,
                Type::Paren(p) => ty = &p.elem,
                Type::Group(g) => ty = &g.elem,
                Type::Path(tp) if tp.qself.is_none() => {
                    if let Some(inner) = unwrap_wrapper_type(&tp.path) {
                        ty = inner;
                    } else {
                        return self.is_client_path(&tp.path, current_mod, block_uses);
                    }
                }
                _ => return false,
            }
        }
        false
    }

    pub(super) fn is_client_segments(
        &self,
        segs: &[String],
        current_mod: &[String],
        block_uses: &[ImportScope],
    ) -> bool {
        let [single] = segs else {
            let Some((last, prefix)) = segs.split_last() else {
                return false;
            };
            if last == "Client" {
                if self.is_module_alias(&prefix[0], current_mod, block_uses) {
                    return true;
                }
                if let Some((alias, mod_prefix)) = prefix.split_last() {
                    if let Some(target_mod) = resolve_relative_segments(current_mod, mod_prefix) {
                        if self
                            .mod_scopes
                            .get(&target_mod)
                            .and_then(|s| s.module_aliases.get(alias))
                            == Some(&true)
                        {
                            return true;
                        }
                    }
                }
            }
            return resolve_relative_segments(current_mod, prefix)
                .and_then(|target| self.mod_scopes.get(&target))
                .and_then(|s| s.client_types.get(last))
                == Some(&true);
        };
        self.is_client_type_name(single, current_mod, block_uses)
    }

    fn is_client_path(
        &self,
        path: &Path,
        current_mod: &[String],
        block_uses: &[ImportScope],
    ) -> bool {
        let segs: Vec<String> = path.segments.iter().map(|s| s.ident.to_string()).collect();
        self.is_client_segments(&segs, current_mod, block_uses)
    }
}
