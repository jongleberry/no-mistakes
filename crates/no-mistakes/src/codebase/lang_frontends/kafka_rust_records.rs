use syn::visit::{self, Visit};
use syn::{Expr, ExprCall, ExprLit, Lit};

pub(super) fn produce_topics(source: &str) -> Vec<String> {
    let Ok(file) = syn::parse_file(source) else {
        return Vec::new();
    };
    let mut visitor = Records::default();
    visitor.visit_file(&file);
    visitor.topics
}

#[derive(Default)]
struct Records {
    topics: Vec<String>,
}

impl<'ast> Visit<'ast> for Records {
    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if let Some(topic) = record_topic(call) {
            self.topics.push(topic);
        }
        visit::visit_expr_call(self, call);
    }
}

fn record_topic(call: &ExprCall) -> Option<String> {
    let Expr::Path(callee) = call.func.as_ref() else {
        return None;
    };
    let mut segments = callee.path.segments.iter().rev();
    if segments.next()?.ident != "to"
        || !matches!(
            segments.next()?.ident.to_string().as_str(),
            "FutureRecord" | "BaseRecord"
        )
    {
        return None;
    }
    let Expr::Lit(ExprLit {
        lit: Lit::Str(literal),
        ..
    }) = call.args.first()?
    else {
        return None;
    };
    let token = literal.token().to_string();
    let body = token.split_once('"')?.1.rsplit_once('"')?.0;
    (!body.is_empty() && !body.contains(['\n', '\r'])).then(|| body.to_string())
}
