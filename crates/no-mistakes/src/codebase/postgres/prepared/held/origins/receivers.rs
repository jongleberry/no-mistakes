use super::{Expr, Origins};
use crate::codebase::postgres::prepared::held::Acquisition;
use syn::Member;

impl Origins {
    pub(in super::super) fn acquisition(&self, expr: &Expr) -> Option<Acquisition> {
        let Expr::MethodCall(call) = super::super::awaited(expr)? else {
            return None;
        };
        if call.method != "acquire" || !call.args.is_empty() {
            return None;
        }
        Some(self.receiver(&call.receiver))
    }

    fn receiver(&self, expr: &Expr) -> Acquisition {
        if let Some(binding) = super::super::name(expr) {
            return Acquisition::Binding(binding);
        }
        if self.permits.initializer(expr) {
            return Acquisition::Other;
        }
        Acquisition::Unknown(render(expr).unwrap_or_else(|| "receiver".into()))
    }
}

fn render(expr: &Expr) -> Option<String> {
    match super::super::unparen(expr) {
        Expr::Reference(reference) => render(&reference.expr),
        Expr::Path(path) => Some(
            path.path
                .segments
                .iter()
                .map(|segment| segment.ident.to_string())
                .collect::<Vec<_>>()
                .join("::"),
        ),
        Expr::Field(field) => {
            let base = render(&field.base)?;
            let member = match &field.member {
                Member::Named(name) => name.to_string(),
                Member::Unnamed(index) => index.index.to_string(),
            };
            Some(format!("{base}.{member}"))
        }
        Expr::MethodCall(call) => Some(format!(
            "{}.{}{}",
            render(&call.receiver)?,
            call.method,
            if call.args.is_empty() { "()" } else { "(..)" }
        )),
        Expr::Call(call) => Some(format!(
            "{}{}",
            render(&call.func)?,
            if call.args.is_empty() { "()" } else { "(..)" }
        )),
        _ => None,
    }
}
