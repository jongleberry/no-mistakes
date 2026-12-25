//! Unified HTTP method and `new Request()` input extraction for `fetch()` calls.

use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, Expression, Program};
use oxc_span::Span;
use std::cell::OnceCell;

mod env;
mod eval;
mod eval_values;
mod request_url;
mod scope_decls;
mod scope_walk;
mod scope_walk_stmts;

#[cfg(test)]
mod tests;

use env::{ConstValue, ScopeIndex};
use eval::BindingLookup;

/// Cached lexical scope facts for one parsed TypeScript/JavaScript program.
///
/// The scope index is built lazily on the first `fetch()` argument that needs
/// identifier or `new Request()` resolution, so files without `fetch()` or with
/// only literal `fetch('/api/x', { method: 'POST' })` calls pay no extra walk.
#[derive(Default)]
pub struct FetchMethodEnv<'p, 'a> {
    program: Option<&'p Program<'a>>,
    source: &'p str,
    built: OnceCell<ScopeIndex>,
}

impl<'p, 'a> FetchMethodEnv<'p, 'a> {
    pub const fn empty() -> Self {
        Self {
            program: None,
            source: "",
            built: OnceCell::new(),
        }
    }

    pub const fn from_program(program: &'p Program<'a>, source: &'p str) -> Self {
        Self {
            program: Some(program),
            source,
            built: OnceCell::new(),
        }
    }

    pub fn from_built_program(
        program: &Program<'_>,
        source: &str,
    ) -> FetchMethodEnv<'static, 'static> {
        let built = OnceCell::new();
        if source.contains("fetch") || source.contains("\\u") || source.contains("\\x") {
            let _ = built.set(ScopeIndex::build(program, source));
        }
        FetchMethodEnv {
            program: None,
            source: "",
            built,
        }
    }

    fn scope_index(&self) -> Option<&ScopeIndex> {
        if let Some(built) = self.built.get() {
            return Some(built);
        }
        let program = self.program?;
        Some(
            self.built
                .get_or_init(|| ScopeIndex::build(program, self.source)),
        )
    }
}

struct EnvLookup<'e, 'p, 'a> {
    env: &'e FetchMethodEnv<'p, 'a>,
}

impl BindingLookup for EnvLookup<'_, '_, '_> {
    fn is_bound(&mut self, span_start: u32) -> bool {
        self.env
            .scope_index()
            .is_some_and(|index| index.is_bound(span_start))
    }

    fn resolve_const(&mut self, span_start: u32) -> Option<ConstValue> {
        self.env.scope_index()?.const_value(span_start).cloned()
    }
}

/// Static URL recovered from a local unescaped `const req = new Request(...)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConstRequestUrl {
    Literal(String),
    Template {
        text: String,
        raw_source: String,
        normalized: String,
        has_expressions: bool,
    },
    LocalOriginUrl(String),
}

/// Unwrapped target argument of `fetch(input, init)`.
#[derive(Clone, Debug)]
pub enum ResolvedFetchInput<'a> {
    Argument(&'a Argument<'a>),
    EmptyRequest {
        raw_source: String,
    },
    ConstRequest {
        url: Option<ConstRequestUrl>,
        raw_ident: &'a str,
    },
}

/// Extract the uppercase HTTP method when statically proven, or `None` when unknown.
pub fn extract_fetch_method<'a>(
    arguments: &[Argument<'a>],
    env: &FetchMethodEnv<'_, 'a>,
) -> Option<String> {
    let mut lookup = EnvLookup { env };
    eval::eval_fetch_args_method(arguments, &mut lookup, 0)
}

/// Unwrap an inline or `const`-bound global `new Request(...)` input argument.
pub fn resolve_fetch_input<'a>(
    arguments: &'a [Argument<'a>],
    source: &'a str,
    env: &FetchMethodEnv<'_, 'a>,
) -> Option<ResolvedFetchInput<'a>> {
    let mut current = arguments.first()?;
    if matches!(current, Argument::SpreadElement(_)) {
        return Some(ResolvedFetchInput::Argument(current));
    }
    let mut lookup = EnvLookup { env };
    for _ in 0..8 {
        let Some(expr) = current.as_expression() else {
            return Some(ResolvedFetchInput::Argument(current));
        };
        match unwrap_ts_wrappers(expr) {
            Expression::NewExpression(new_expr)
                if eval_values::is_global_request_new(new_expr, &mut lookup) =>
            {
                let Some(inner) = new_expr.arguments.first() else {
                    let raw = slice_span(source, new_expr.span).unwrap_or("new Request()");
                    return Some(ResolvedFetchInput::EmptyRequest {
                        raw_source: raw.to_string(),
                    });
                };
                if matches!(inner, Argument::SpreadElement(_)) {
                    return Some(ResolvedFetchInput::Argument(inner));
                }
                current = inner;
            }
            Expression::Identifier(ident) => {
                if let Some(ConstValue::Request { url, .. }) =
                    lookup.resolve_const(ident.span.start)
                {
                    return Some(ResolvedFetchInput::ConstRequest {
                        url,
                        raw_ident: ident.name.as_str(),
                    });
                }
                return Some(ResolvedFetchInput::Argument(current));
            }
            _ => return Some(ResolvedFetchInput::Argument(current)),
        }
    }
    Some(ResolvedFetchInput::Argument(current))
}

pub(crate) fn slice_span(source: &str, span: Span) -> Option<&str> {
    let (start, end) = (span.start as usize, span.end as usize);
    (start <= end
        && end <= source.len()
        && source.is_char_boundary(start)
        && source.is_char_boundary(end))
    .then(|| source[start..end].trim())
}
