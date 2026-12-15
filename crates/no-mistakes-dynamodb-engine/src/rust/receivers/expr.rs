use super::RustClientContext;
use syn::{Expr, Member};

impl RustClientContext {
    fn struct_has_client_field(&self, struct_name: &str, field_name: &str) -> bool {
        self.struct_client_fields
            .get(struct_name)
            .is_some_and(|fields| fields.contains(field_name))
    }

    pub(in super::super) fn is_dynamo_client_expr(
        &self,
        expr: &Expr,
        is_bound: &impl Fn(&str) -> bool,
        current_mod: &[String],
        block_uses: &[super::ImportScope],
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
                            [single] => self.is_client_type_name(single, current_mod, block_uses),
                            [first, .., last] => {
                                last == "Client"
                                    && self.is_module_alias(first, current_mod, block_uses)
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

pub(super) fn unwrap_expr(mut expr: &Expr) -> &Expr {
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
