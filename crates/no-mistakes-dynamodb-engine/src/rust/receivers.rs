mod collect;

use rustc_hash::{FxHashMap, FxHashSet};
use syn::{Expr, GenericArgument, Member, Path, PathArguments, Type};

#[derive(Debug, Default)]
pub(super) struct RustClientContext {
    pub(super) client_type_names: FxHashSet<String>,
    pub(super) module_aliases: FxHashSet<String>,
    pub(super) struct_client_fields: FxHashMap<String, FxHashSet<String>>,
}

impl RustClientContext {
    pub(super) fn from_file(file: &syn::File) -> Self {
        let mut ctx = Self::default();
        ctx.module_aliases.insert("aws_sdk_dynamodb".to_owned());
        collect::collect_uses(file, &mut ctx);
        collect::collect_structs(file, &mut ctx);
        ctx
    }

    pub(super) fn struct_type_name(&self, mut ty: &Type) -> Option<String> {
        for _ in 0..8 {
            match ty {
                Type::Reference(r) => ty = &r.elem,
                Type::Paren(p) => ty = &p.elem,
                Type::Group(g) => ty = &g.elem,
                Type::Path(tp) if tp.qself.is_none() => {
                    if let Some(inner) = unwrap_wrapper_type(&tp.path) {
                        ty = inner;
                    } else {
                        let name = tp.path.segments.last()?.ident.to_string();
                        return self
                            .struct_client_fields
                            .contains_key(&name)
                            .then_some(name);
                    }
                }
                _ => return None,
            }
        }
        None
    }

    pub(super) fn struct_expr_name(&self, expr: &Expr) -> Option<String> {
        let unwrapped = unwrap_expr(expr);
        if let Expr::Struct(s) = unwrapped {
            let name = s.path.segments.last()?.ident.to_string();
            return self
                .struct_client_fields
                .contains_key(&name)
                .then_some(name);
        }
        None
    }

    pub(super) fn is_dynamo_client_type(&self, mut ty: &Type) -> bool {
        for _ in 0..8 {
            match ty {
                Type::Reference(r) => ty = &r.elem,
                Type::Paren(p) => ty = &p.elem,
                Type::Group(g) => ty = &g.elem,
                Type::Path(tp) if tp.qself.is_none() => {
                    if let Some(inner) = unwrap_wrapper_type(&tp.path) {
                        ty = inner;
                    } else {
                        return self.is_client_path(&tp.path);
                    }
                }
                _ => return false,
            }
        }
        false
    }

    fn is_client_path(&self, path: &Path) -> bool {
        let segs: Vec<String> = path.segments.iter().map(|s| s.ident.to_string()).collect();
        if segs.len() == 1 {
            return self.client_type_names.contains(&segs[0]);
        }
        segs.last().is_some_and(|last| last == "Client")
            && segs.iter().any(|s| self.module_aliases.contains(s))
    }

    fn struct_has_client_field(&self, struct_name: &str, field_name: &str) -> bool {
        self.struct_client_fields
            .get(struct_name)
            .is_some_and(|fields| fields.contains(field_name))
    }

    pub(super) fn is_dynamo_client_expr(
        &self,
        expr: &Expr,
        is_bound: &impl Fn(&str) -> bool,
        current_impl: Option<&str>,
        var_struct: &impl Fn(&str) -> Option<String>,
    ) -> bool {
        match unwrap_expr(expr) {
            Expr::Path(p) => p
                .path
                .get_ident()
                .is_some_and(|id| is_bound(&id.to_string())),
            Expr::Field(f) => {
                let Member::Named(field_id) = &f.member else {
                    return false;
                };
                let field_name = field_id.to_string();
                let Expr::Path(base) = unwrap_expr(&f.base) else {
                    return false;
                };
                let Some(ident) = base.path.get_ident() else {
                    return false;
                };
                let owner_name = ident.to_string();
                if owner_name == "self" {
                    current_impl.is_some_and(|ty| self.struct_has_client_field(ty, &field_name))
                } else {
                    var_struct(&owner_name)
                        .is_some_and(|ty| self.struct_has_client_field(&ty, &field_name))
                }
            }
            Expr::Call(call) => {
                if let Expr::Path(p) = &*call.func {
                    let segs: Vec<String> = p
                        .path
                        .segments
                        .iter()
                        .map(|s| s.ident.to_string())
                        .collect();
                    if segs
                        .last()
                        .is_some_and(|m| matches!(m.as_str(), "new" | "from_conf" | "from_env"))
                    {
                        let prefix = &segs[..segs.len() - 1];
                        return match prefix {
                            [single] => self.client_type_names.contains(single),
                            [first, .., last] => {
                                last == "Client" && self.module_aliases.contains(first)
                            }
                            [] => false,
                        };
                    }
                }
                false
            }
            _ => false,
        }
    }
}

fn unwrap_expr(mut expr: &Expr) -> &Expr {
    for _ in 0..8 {
        match expr {
            Expr::Reference(r) => expr = &r.expr,
            Expr::Paren(p) => expr = &p.expr,
            Expr::Unary(u) if matches!(u.op, syn::UnOp::Deref(_)) => expr = &u.expr,
            Expr::Await(a) => expr = &a.base,
            Expr::Try(t) => expr = &t.expr,
            Expr::MethodCall(mc)
                if matches!(
                    mc.method.to_string().as_str(),
                    "clone" | "as_ref" | "as_deref" | "unwrap" | "expect"
                ) =>
            {
                expr = &mc.receiver;
            }
            _ => break,
        }
    }
    expr
}

fn unwrap_wrapper_type(path: &Path) -> Option<&Type> {
    let seg = path.segments.last()?;
    let name = seg.ident.to_string();
    if !matches!(
        name.as_str(),
        "Box" | "Arc" | "Rc" | "Option" | "OnceLock" | "OnceCell" | "Mutex" | "RwLock"
    ) {
        return None;
    }
    let PathArguments::AngleBracketed(args) = &seg.arguments else {
        return None;
    };
    args.args.iter().find_map(|arg| match arg {
        GenericArgument::Type(ty) => Some(ty),
        _ => None,
    })
}
