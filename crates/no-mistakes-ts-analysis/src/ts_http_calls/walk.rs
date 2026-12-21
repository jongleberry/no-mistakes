use super::HttpCall;
use crate::text::byte_offset_to_line;
use crate::ts_routes::refs::normalize_template;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, CallExpression, ExportDefaultDeclaration, ExportDefaultDeclarationKind, Expression,
    ObjectExpression, ObjectPropertyKind, Program,
};
use oxc_ast_visit::{walk, Visit};

const HTTP_VERBS: &[&str] = &["get", "post", "put", "patch", "delete", "head", "options"];

pub(super) fn extract_http_calls_from_program(
    program: &Program<'_>,
    source: &str,
    prefixes: &[&str],
) -> Vec<HttpCall> {
    let mut visitor = HttpCallVisitor {
        source,
        prefixes,
        http_ok: true,
        results: Vec::new(),
    };
    visitor.visit_program(program);
    visitor.results
}

pub fn record_http_call(
    call: &CallExpression<'_>,
    source: &str,
    prefixes: &[&str],
    out: &mut Vec<HttpCall>,
) {
    let line = byte_offset_to_line(source, call.span.start as usize);
    let verb_method = match &call.callee {
        Expression::StaticMemberExpression(member) => {
            let name = member.property.name.as_str();
            HTTP_VERBS
                .contains(&name)
                .then(|| name.to_ascii_uppercase())
        }
        _ => None,
    };
    let is_fetch_call = verb_method.is_none()
        && matches!(
            unwrap_ts_wrappers(&call.callee),
            Expression::Identifier(id) if id.name.as_str() == "fetch"
        );
    if verb_method.is_none() && !is_fetch_call {
        return;
    }
    let Some(path) = static_path_arg(&call.arguments, 0) else {
        return;
    };
    if prefixes.iter().any(|prefix| path.starts_with(*prefix)) {
        let method = if is_fetch_call {
            fetch_method_arg(&call.arguments)
        } else {
            verb_method
        };
        out.push(HttpCall { path, line, method });
    }
}

pub fn export_default_allows_http(decl: &ExportDefaultDeclaration<'_>) -> bool {
    matches!(
        &decl.declaration,
        ExportDefaultDeclarationKind::FunctionDeclaration(_)
            | ExportDefaultDeclarationKind::ArrowFunctionExpression(_)
    )
}

struct HttpCallVisitor<'a, 'b> {
    source: &'a str,
    prefixes: &'b [&'a str],
    http_ok: bool,
    results: Vec<HttpCall>,
}

impl<'a> Visit<'a> for HttpCallVisitor<'a, '_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if self.http_ok {
            record_http_call(call, self.source, self.prefixes, &mut self.results);
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_export_default_declaration(&mut self, decl: &ExportDefaultDeclaration<'a>) {
        let previous = self.http_ok;
        if !export_default_allows_http(decl) {
            self.http_ok = false;
        }
        walk::walk_export_default_declaration(self, decl);
        self.http_ok = previous;
    }
}

fn static_path_arg(args: &[Argument], index: usize) -> Option<String> {
    match args.get(index)? {
        Argument::StringLiteral(s) => Some(no_mistakes_ts_facts::ast::js_literal(s).into_owned()),
        Argument::TemplateLiteral(tl) if tl.expressions.is_empty() => Some(normalize_template(tl)),
        _ => None,
    }
}

fn fetch_method_arg(args: &[Argument<'_>]) -> Option<String> {
    let Some(init_arg) = args.get(1) else {
        return Some("GET".to_string());
    };
    let expr = init_arg.as_expression()?;
    match unwrap_ts_wrappers(expr) {
        Expression::ObjectExpression(obj) => fetch_method_from_object(obj),
        Expression::Identifier(id) if id.name.as_str() == "undefined" => Some("GET".to_string()),
        Expression::NullLiteral(_) => Some("GET".to_string()),
        _ => None,
    }
}

fn fetch_method_from_object(obj: &ObjectExpression<'_>) -> Option<String> {
    let mut found: Option<Option<String>> = None;
    let mut has_spread = false;
    for prop in &obj.properties {
        match prop {
            ObjectPropertyKind::ObjectProperty(p) if !p.key.is_computed() => {
                if no_mistakes_ts_facts::ast::property_key_name(&p.key).as_deref() == Some("method")
                {
                    found =
                        Some(static_string_expr(&p.value).map(|s| s.trim().to_ascii_uppercase()));
                }
            }
            ObjectPropertyKind::SpreadProperty(_) => {
                has_spread = true;
                if found.is_some() {
                    found = Some(None);
                }
            }
            _ => {}
        }
    }
    match found {
        Some(Some(method)) if !method.is_empty() => Some(method),
        Some(_) => None,
        None if has_spread => None,
        None => Some("GET".to_string()),
    }
}

fn static_string_expr(expr: &Expression<'_>) -> Option<String> {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(s) => Some(no_mistakes_ts_facts::ast::js_literal(s).into_owned()),
        Expression::TemplateLiteral(tl) if tl.expressions.is_empty() => {
            Some(normalize_template(tl))
        }
        _ => None,
    }
}
