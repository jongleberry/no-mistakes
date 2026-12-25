//! Unified HTTP method and `new Request()` input extraction for `fetch()` calls.

use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, Expression, Program};
use oxc_semantic::Semantic;
use oxc_span::Span;
use std::cell::OnceCell;

mod env;
mod eval;
mod eval_values;
mod memo_eval;
mod preflight;
mod request_type;
mod request_url;
mod semantic_collect;

#[cfg(test)]
mod tests;

use env::{ConstValue, EnvLookup, ScopeIndex};
pub(crate) use request_url::extract_local_origin_url;

/// Cached `oxc_semantic` scope facts for one parsed TypeScript/JavaScript program.
///
/// `from_program` and `from_program_with_semantic` build the index lazily on the
/// first lookup that needs scope resolution, reusing the caller's `Semantic` when
/// one is supplied. `from_built_program` and `from_built_program_with_semantic`
/// skip files without `fetch` (or `\u`/`\x` escapes), then check
/// [`preflight::program_needs_fetch_scope`] and build the index up front only
/// when a `fetch()` call needs scope or `new Request()` resolution.
#[derive(Default)]
pub struct FetchMethodEnv<'p, 'a> {
    program: Option<&'p Program<'a>>,
    source: &'p str,
    semantic: Option<&'p Semantic<'a>>,
    built: OnceCell<ScopeIndex>,
}

impl<'p, 'a> FetchMethodEnv<'p, 'a> {
    pub const fn empty() -> Self {
        Self {
            program: None,
            source: "",
            semantic: None,
            built: OnceCell::new(),
        }
    }

    pub const fn from_program(program: &'p Program<'a>, source: &'p str) -> Self {
        Self::from_program_with_semantic(program, source, None)
    }

    pub const fn from_program_with_semantic(
        program: &'p Program<'a>,
        source: &'p str,
        semantic: Option<&'p Semantic<'a>>,
    ) -> Self {
        Self {
            program: Some(program),
            source,
            semantic,
            built: OnceCell::new(),
        }
    }

    pub fn from_built_program(
        program: &Program<'_>,
        source: &str,
    ) -> FetchMethodEnv<'static, 'static> {
        Self::from_built_program_with_semantic(program, source, None)
    }

    pub fn from_built_program_with_semantic(
        program: &Program<'_>,
        source: &str,
        semantic: Option<&Semantic<'_>>,
    ) -> FetchMethodEnv<'static, 'static> {
        let built = OnceCell::new();
        if (source.contains("fetch") || source.contains("\\u") || source.contains("\\x"))
            && preflight::program_needs_fetch_scope(program)
        {
            let _ = built.set(ScopeIndex::build(program, source, semantic));
        }
        FetchMethodEnv {
            program: None,
            source: "",
            semantic: None,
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
                .get_or_init(|| ScopeIndex::build(program, self.source, self.semantic)),
        )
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
    eval::eval_fetch_args_method(arguments, &mut EnvLookup(env), 0)
}

/// Unwrap an inline or `const`-bound global `new Request(...)` input argument.
pub fn resolve_fetch_input<'a>(
    arguments: &'a [Argument<'a>],
    source: &'a str,
    env: &FetchMethodEnv<'_, 'a>,
) -> Option<ResolvedFetchInput<'a>> {
    let mut current = arguments.first()?;
    let mut lookup = EnvLookup(env);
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
                current = inner;
            }
            Expression::Identifier(ident) => {
                if let Some(ConstValue::Request { url, .. }) =
                    eval::BindingLookup::resolve_const(&mut lookup, ident)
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
    source
        .get(span.start as usize..span.end as usize)
        .map(str::trim)
}
