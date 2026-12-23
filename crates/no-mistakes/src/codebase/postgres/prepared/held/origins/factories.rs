use super::{Expr, Origin, Origins, Pat, ReturnType, Stmt, Type};
use syn::{GenericArgument, PathArguments};

impl Origins {
    pub(super) fn outputs(&self, ty: &Type) -> (Origin, Origin) {
        let direct = self.pool_type(ty);
        let inner = success_type(ty).map_or(Origin::Unknown, |inner| self.pool_type(inner));
        (direct, inner)
    }

    pub(in super::super) fn is_permit(&self, expr: &Expr) -> bool {
        self.permits.initializer(expr)
    }

    pub(in super::super) fn scoped(&self, sig: &syn::Signature, self_type: Option<&str>) -> Self {
        let mut scoped = self.clone();
        if let Some(owner) = self_type {
            scoped.permits.declare_self(owner);
        }
        for arg in &sig.inputs {
            let syn::FnArg::Typed(arg) = arg else {
                continue;
            };
            let Pat::Ident(id) = &*arg.pat else { continue };
            let name = id.ident.to_string();
            let origin = self.pool_type(&arg.ty);
            scoped.declared.insert(name.clone(), origin);
            scoped.permits.declare(&name, &arg.ty);
            if origin == Origin::Unknown {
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

    pub(super) fn binding(&mut self, binding: &str, stmt: &Stmt, expr: &Expr) -> Origin {
        let permit = self.permits.initializer(expr);
        if let Stmt::Local(local) = stmt {
            self.declared.remove(binding);
            self.permits.forget(binding);
            if let Pat::Type(p) = &local.pat {
                if !matches!(*p.ty, Type::Infer(_)) {
                    self.permits.declare(binding, &p.ty);
                    self.declared.insert(binding.into(), self.pool_type(&p.ty));
                }
            }
        }
        if let Some(origin) = self.declared.get(binding) {
            return *origin;
        }
        if permit {
            return Origin::Other;
        }
        if let Some((_, origin)) = self.field_access(expr) {
            return origin;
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
            factory_name(&call.func).and_then(|name| self.factories.get(&name))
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

fn factory_name(expr: &Expr) -> Option<String> {
    if let Expr::Path(p) = expr {
        let segments = &p.path.segments;
        if segments.len() == 2 && segments[0].ident == "self" {
            return Some(format!("self::{}", segments[1].ident));
        }
    }
    super::super::owned(expr)
}
