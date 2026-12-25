use anyhow::Result;
use oxc_allocator::Allocator;
use oxc_ast::ast::{ArrowFunctionBody, FunctionBody, Program, Statement};
use oxc_parser::{config::TokensParserConfig, ParseOptions, Parser, ParserReturn};
#[doc(hidden)]
pub use oxc_parser::{Kind as TokenKind, Token};
use oxc_span::SourceType;
use std::{cell::RefCell, path::Path, sync::Arc};

mod expression;
mod js_string;
mod lexical_bindings;
mod module_names;
mod parse_count;
mod parsed_cache;
mod source_kind;
pub use expression::{binary_concat_path_text, expression_path, span_text, template_literal_text};
pub use js_string::{
    computed_property_name, js_literal, js_literal_has_lone_surrogate, member_property_name,
    module_export_name, property_key_name, template_quasi_text,
};
pub use lexical_bindings::{
    for_each_binding_name, for_each_bound_identifier, value_binding_spans,
    value_binding_spans_from_semantic,
};
#[doc(hidden)]
pub use parse_count::ParseCountRegistry;
#[cfg(any(test, feature = "parse-count"))]
pub use parse_count::{begin_parse_count, begin_parse_count_this_thread, finish_parse_count};
pub use parsed_cache::offset::current_diagnostic_offset;
pub use parsed_cache::{legacy_symbols_share_standard_parse, ParsedProgramCache};
pub use source_kind::{parse_symbols, source_type};

thread_local! {
    static REQUEST_PARSE_CACHES: RefCell<Vec<ParsedProgramCache>> = const { RefCell::new(Vec::new()) };
}

struct RequestParseCacheGuard;

impl Drop for RequestParseCacheGuard {
    fn drop(&mut self) {
        REQUEST_PARSE_CACHES.with(|caches| {
            caches
                .borrow_mut()
                .pop()
                .expect("request parse cache must be active");
        });
    }
}

pub fn current_request_parse_cache() -> Option<ParsedProgramCache> {
    REQUEST_PARSE_CACHES.with(|caches| caches.borrow().last().cloned())
}

/// Statement scans ignore concise arrow expressions, which have no `FunctionBody`.
pub fn arrow_function_body<'a>(body: &'a ArrowFunctionBody<'a>) -> Option<&'a FunctionBody<'a>> {
    match body {
        ArrowFunctionBody::FunctionBody(body) => Some(body),
        _ => None,
    }
}

pub fn arrow_function_body_statements<'a>(
    body: &'a ArrowFunctionBody<'a>,
) -> Option<&'a [Statement<'a>]> {
    arrow_function_body(body).map(|body| body.statements.as_slice())
}

pub fn request_parse_cache_active() -> bool {
    REQUEST_PARSE_CACHES.with(|caches| !caches.borrow().is_empty())
}

/// Drop programs retained by the current request parse cache.
/// Public so the CLI check runner can release ASTs after fact collection.
#[doc(hidden)]
pub fn clear_request_parse_cache() {
    if let Some(cache) = current_request_parse_cache() {
        cache.clear();
    }
}

/// Drop every cached parse mode for one path on the current request.
#[doc(hidden)]
pub fn evict_request_parse_cache_path(path: &Path) {
    if let Some(cache) = current_request_parse_cache() {
        cache.remove_path(path);
    }
}

/// Number of programs retained by the current request parse cache.
#[doc(hidden)]
pub fn request_parse_cache_len() -> usize {
    current_request_parse_cache().map_or(0, |cache| cache.entry_count())
}

#[doc(hidden)]
pub fn with_request_parse_cache<T>(collect: impl FnOnce() -> T) -> T {
    let cache = current_request_parse_cache().unwrap_or_default();
    REQUEST_PARSE_CACHES.with(|caches| caches.borrow_mut().push(cache));
    let _guard = RequestParseCacheGuard;
    collect()
}

/// Install a parse cache owned by this call.
/// Unlike [`with_request_parse_cache`], this never clones a cache already on
/// the worker. Nested Rayon work on the shared pool can otherwise inherit
/// another request's path-keyed programs.
#[doc(hidden)]
pub fn with_owned_request_parse_cache<T>(collect: impl FnOnce() -> T) -> T {
    REQUEST_PARSE_CACHES.with(|caches| caches.borrow_mut().push(ParsedProgramCache::default()));
    let _guard = RequestParseCacheGuard;
    collect()
}

mod token_demand;
pub use token_demand::{with_cached_tokens, with_token_demand, with_token_paths};
mod package_mode;
pub use package_mode::with_top_level_return;

pub fn parse<'a>(
    path: &Path,
    allocator: &'a Allocator,
    source: &'a str,
    source_type: SourceType,
) -> ParserReturn<'a> {
    #[cfg(any(test, feature = "parse-count"))]
    parse_count::record_parse_path(path);
    module_names::enforce(
        crate::hooks::trace_file(
            crate::hooks::FilePass::Parse,
            path,
            source.len() as u64,
            || {
                let parser =
                    Parser::new(allocator, source, source_type).with_options(ParseOptions {
                        allow_return_outside_function: package_mode::allows_top_level_return(path),
                        ..ParseOptions::default()
                    });
                if token_demand::requested(path) {
                    parser.with_config(TokensParserConfig).parse()
                } else {
                    parser.parse()
                }
            },
        ),
        allocator,
    )
}

pub fn with_program<T>(
    path: &Path,
    source: &str,
    analyze: impl for<'a> FnOnce(&'a Program<'a>, &'a str) -> T,
) -> Result<T> {
    if let Some(cache) = current_request_parse_cache() {
        return cache
            .with_program(path, Arc::from(source), analyze)
            .map_err(|error| {
                anyhow::anyhow!(crate::syntax_error::located(path.display(), &error))
            });
    }
    ParsedProgramCache::default()
        .with_program(path, Arc::from(source), analyze)
        .map_err(|error| anyhow::anyhow!(crate::syntax_error::located(path.display(), &error)))
}

/// Parse strictly, reporting physical parser invocations through `on_parse`.
pub fn with_program_observed<T>(
    path: &Path,
    source: Arc<str>,
    on_parse: impl FnOnce(),
    analyze: impl for<'a> FnOnce(&'a Program<'a>, &'a str) -> T,
) -> Result<T> {
    let cache = current_request_parse_cache().unwrap_or_default();
    cache
        .with_program_observed(path, source, on_parse, analyze)
        .map_err(|error| anyhow::anyhow!(crate::syntax_error::located(path.display(), &error)))
}

/// Recovered parse that additionally reports whether the parser panicked.
/// `on_parse` runs only for a physical parser invocation, not for a
/// request-cache hit. General recovered consumers may use partial ASTs; fact
/// collectors can preserve the panic distinction for sound consumers.
pub fn with_recovered_program_status_observed<T>(
    path: &Path,
    source: Arc<str>,
    on_parse: impl FnOnce(),
    analyze: impl for<'a> FnOnce(&'a Program<'a>, &'a str, Option<String>, bool) -> T,
) -> Result<T> {
    let cache = current_request_parse_cache().unwrap_or_default();
    cache
        .with_recovered_program_status_observed(path, source, on_parse, analyze)
        .map_err(|error| anyhow::anyhow!(crate::syntax_error::located(path.display(), &error)))
}

mod compatibility;
pub use compatibility::{
    with_legacy_symbols_program_observed, with_recovered_typescript_program_observed,
};

#[cfg(test)]
pub(crate) mod tests;
