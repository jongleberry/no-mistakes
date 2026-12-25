use super::HttpCall;
use crate::fetch_method::{
    extract_fetch_method, resolve_fetch_input, ConstRequestUrl, FetchMethodEnv, ResolvedFetchInput,
};
use crate::text::byte_offset_to_line;
use crate::ts_routes::refs::normalize_template;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, CallExpression, ExportDefaultDeclaration, ExportDefaultDeclarationKind, Expression,
    Program,
};
use oxc_ast_visit::{walk, Visit};

const HTTP_VERBS: &[&str] = &["get", "post", "put", "patch", "delete", "head", "options"];

pub(super) fn extract_http_calls_from_program(
    program: &Program<'_>,
    source: &str,
    prefixes: &[&str],
) -> Vec<HttpCall> {
    let env = FetchMethodEnv::from_program(program, source);
    let mut visitor = HttpCallVisitor {
        source,
        prefixes,
        env: &env,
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
    record_http_call_with_env(call, source, prefixes, &FetchMethodEnv::empty(), out);
}

pub fn record_http_call_with_env<'a>(
    call: &CallExpression<'a>,
    source: &str,
    prefixes: &[&str],
    env: &FetchMethodEnv<'_, 'a>,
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
    let path = if is_fetch_call {
        fetch_static_path(&call.arguments, source, env)
    } else {
        call.arguments.first().and_then(static_path_from_arg)
    };
    let Some(path) = path else {
        return;
    };
    if prefixes.iter().any(|prefix| path.starts_with(*prefix)) {
        let method = if is_fetch_call {
            extract_fetch_method(&call.arguments, env)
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

struct HttpCallVisitor<'p, 'a> {
    source: &'p str,
    prefixes: &'p [&'p str],
    env: &'p FetchMethodEnv<'p, 'a>,
    http_ok: bool,
    results: Vec<HttpCall>,
}

impl<'a> Visit<'a> for HttpCallVisitor<'_, 'a> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if self.http_ok {
            record_http_call_with_env(
                call,
                self.source,
                self.prefixes,
                self.env,
                &mut self.results,
            );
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

fn fetch_static_path<'a>(
    args: &'a [Argument<'a>],
    source: &'a str,
    env: &FetchMethodEnv<'_, 'a>,
) -> Option<String> {
    match resolve_fetch_input(args, source, env)? {
        ResolvedFetchInput::Argument(arg) => static_path_from_arg(arg),
        ResolvedFetchInput::ConstRequest {
            url: Some(ConstRequestUrl::Literal(path)),
            ..
        } => Some(path),
        ResolvedFetchInput::ConstRequest {
            url:
                Some(ConstRequestUrl::Template {
                    text,
                    has_expressions: false,
                    ..
                }),
            ..
        } => Some(text),
        _ => None,
    }
}

fn static_path_from_arg(arg: &Argument<'_>) -> Option<String> {
    match unwrap_ts_wrappers(arg.as_expression()?) {
        Expression::StringLiteral(s) => Some(no_mistakes_ts_facts::ast::js_literal(s).into_owned()),
        Expression::TemplateLiteral(tl) if tl.expressions.is_empty() => {
            Some(normalize_template(tl))
        }
        _ => None,
    }
}
