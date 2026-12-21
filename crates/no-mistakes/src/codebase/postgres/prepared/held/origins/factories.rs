use super::{Expr, Origin, Origins, Pat, ReturnType, Stmt, Type};
use syn::{GenericArgument, PathArguments};

impl Origins {
    pub(super) fn outputs(&self, ty: &Type) -> (Origin, Origin) {
        let direct = self.pool_type(ty);
        let inner = success_type(ty).map_or(Origin::Unknown, |inner| self.pool_type(inner));
        (direct, inner)
    }

    pub(in super::super) fn scoped(&self, function: &syn::ItemFn) -> Self {
        let mut scoped = self.clone();
        for arg in &function.sig.inputs {
            let syn::FnArg::Typed(arg) = arg else {
                continue;
            };
            let Pat::Ident(id) = &*arg.pat else { continue };
            let name = id.ident.to_string();
            if self.pool_type(&arg.ty) == Origin::Unknown {
                scoped.unknown_values.insert(name.clone());
            } else {
                scoped.unknown_values.remove(&name);
            }
            scoped.factories.remove(&name);
            if let Type::FnPtr(callback) = &*arg.ty {
                if let ReturnType::Type(_, result) = &callback.output {
                    scoped.factories.insert(name, self.outputs(result));
                }
            }
        }
        scoped
    }

    pub(super) fn binding(&self, stmt: &Stmt, expr: &Expr) -> Origin {
        if let Stmt::Local(local) = stmt {
            if let Pat::Type(p) = &local.pat {
                if !matches!(*p.ty, Type::Infer(_)) {
                    return self.pool_type(&p.ty);
                }
            }
        }
        let inner = match expr {
            Expr::Try(t) => &*t.expr,
            _ => expr,
        };
        let awaited = super::super::awaited(inner);
        let call = match awaited.unwrap_or(inner) {
            Expr::Call(call) => call,
            Expr::Lit(_) => return Origin::Other,
            // rebind propagates the source binding's identity for named aliases.
            _ if super::super::name(expr).is_some() => return Origin::Other,
            _ => return Origin::Unknown,
        };
        let Some((direct, success)) =
            super::super::owned(&call.func).and_then(|name| self.factories.get(&name))
        else {
            return Origin::Unknown;
        };
        if matches!(expr, Expr::Try(_)) {
            *success
        } else {
            *direct
        }
    }
}

fn success_type(ty: &Type) -> Option<&Type> {
    let Type::Path(path) = ty else { return None };
    let last = path.path.segments.last()?;
    if last.ident != "Result" && last.ident != "Option" {
        return None;
    }
    let PathArguments::AngleBracketed(args) = &last.arguments else {
        return None;
    };
    match args.args.first()? {
        GenericArgument::Type(inner) => Some(inner),
        _ => None,
    }
}
