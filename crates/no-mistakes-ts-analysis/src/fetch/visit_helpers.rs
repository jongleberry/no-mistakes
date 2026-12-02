use crate::fetch::cache_opts::{
    cache_wrapper_name, extract_fetch_cache_options, infer_cached_wrapper_name,
};
use crate::fetch::types::{
    CacheKind, FetchOccurrence, FetchSide, SkippedHttpHelperCall, SkippedHttpHelperReason,
    SourceType, UrlExtraction,
};
use crate::fetch::url_extract::extract_url_from_argument;
use crate::fetch::visitor::FetchVisitor;
use crate::text::byte_offset_to_line;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_span::GetSpan;

pub fn try_extract_fetch<'a>(
    expr: &CallExpression<'a>,
    visitor: &mut FetchVisitor<'a>,
) -> Option<FetchOccurrence> {
    let helper = match &expr.callee {
        Expression::Identifier(ident)
            if !visitor.helpers_only
                && ident.name.as_ref() == "fetch"
                && !visitor.is_fetch_shadowed() =>
        {
            None
        }
        callee => Some(configured_method(callee, visitor)?),
    };

    let mut method = helper.map_or_else(
        || "GET".to_string(),
        |(method, _)| method.to_ascii_uppercase(),
    );
    let mut cached = false;
    let mut cache_kind = CacheKind::None;
    let line = byte_offset_to_line(visitor.source, expr.span().start as usize) as usize;

    let UrlExtraction {
        path,
        raw_path,
        is_dynamic,
        is_unsupported,
    } = if let Some((_, url_index)) = helper {
        match helper_url(&expr.arguments, *url_index, visitor.source) {
            Ok(url) => url,
            Err(reason) => {
                if visitor.helpers_only {
                    visitor
                        .skipped_helpers
                        .push(SkippedHttpHelperCall { line, reason });
                }
                return None;
            }
        }
    } else {
        expr.arguments.first().map_or_else(
            || UrlExtraction {
                path: "unknown".to_string(),
                raw_path: "unknown".to_string(),
                is_dynamic: true,
                is_unsupported: true,
            },
            |arg| extract_url_from_argument(arg, visitor.source),
        )
    };

    if let Some(ck) = &visitor.cached_kind {
        cached = true;
        cache_kind = ck.clone();
    }

    if let Some(Argument::ObjectExpression(obj)) =
        helper.is_none().then(|| expr.arguments.get(1)).flatten()
    {
        for prop in &obj.properties {
            if let oxc_ast::ast::ObjectPropertyKind::ObjectProperty(p) = prop {
                if let Some(name) = no_mistakes_ts_facts::ast::property_key_name(&p.key) {
                    if name.as_ref() == "method" {
                        if let Expression::StringLiteral(s) = &p.value {
                            method = no_mistakes_ts_facts::ast::js_literal(s).into_owned();
                        }
                    }
                }
            }
        }
        let (seen_cached, seen_cache_kind) = extract_fetch_cache_options(obj);
        if !cached {
            cached = seen_cached;
            cache_kind = seen_cache_kind;
        }
    }

    let side = if visitor.is_client {
        FetchSide::Client
    } else {
        FetchSide::Server
    };

    Some(FetchOccurrence {
        path,
        raw_path,
        method,
        file: visitor.file.clone(),
        line,
        side,
        rsc: !visitor.is_client && !visitor.is_route_handler,
        cached,
        cache_kind,
        cached_function: visitor.cached_function.clone(),
        dynamic: is_dynamic,
        unsupported: is_unsupported,
        function_name: visitor.current_function_name(),
        conditional: visitor.conditional_depth > 0,
        in_promise_all: visitor.promise_all_depth > 0,
        error_handled: visitor.try_depth > 0,
        source_type: SourceType::from_file_stem(&visitor.file),
    })
}

fn configured_method<'v>(
    callee: &Expression<'_>,
    visitor: &'v FetchVisitor<'_>,
) -> Option<&'v (String, usize)> {
    let (object, property) = match callee {
        Expression::StaticMemberExpression(member) => (
            &member.object,
            std::borrow::Cow::Borrowed(member.property.name.as_ref()),
        ),
        Expression::ComputedMemberExpression(member) => {
            let Expression::StringLiteral(literal) = &member.expression else {
                return None;
            };
            (
                &member.object,
                no_mistakes_ts_facts::ast::js_literal(literal),
            )
        }
        _ => return None,
    };
    let Expression::Identifier(object) = object else {
        return None;
    };
    visitor
        .helper_references
        .get(&object.reference_id.get()?)?
        .iter()
        .find(|(method, _)| method == property.as_ref())
}

fn helper_url(
    arguments: &[Argument<'_>],
    url_index: usize,
    source: &str,
) -> Result<UrlExtraction, SkippedHttpHelperReason> {
    use SkippedHttpHelperReason::{DynamicUrl, SpreadBeforeUrl, UnsupportedUrl};

    if arguments
        .iter()
        .take(url_index)
        .any(|arg| matches!(arg, Argument::SpreadElement(_)))
    {
        return Err(SpreadBeforeUrl);
    }
    match arguments.get(url_index) {
        Some(arg @ Argument::StringLiteral(_)) => Ok(extract_url_from_argument(arg, source)),
        Some(arg @ Argument::TemplateLiteral(template)) if template.expressions.is_empty() => {
            Ok(extract_url_from_argument(arg, source))
        }
        Some(Argument::Identifier(_) | Argument::TemplateLiteral(_)) => Err(DynamicUrl),
        _ => Err(UnsupportedUrl),
    }
}

pub fn enter_cache_wrapper<'a>(
    expr: &CallExpression<'a>,
    visitor: &mut FetchVisitor<'a>,
) -> (Option<String>, Option<CacheKind>) {
    let (wrapper_name, cached_kind) = cache_wrapper_name(expr).unwrap();
    let previous_cached_function = visitor.cached_function.clone();
    let previous_cached_kind = visitor.cached_kind.clone();
    visitor.cached_function =
        infer_cached_wrapper_name(visitor.source, expr).or(Some(wrapper_name));
    visitor.cached_kind = Some(cached_kind);
    (previous_cached_function, previous_cached_kind)
}

pub fn leave_cache_wrapper(
    visitor: &mut FetchVisitor<'_>,
    previous_cached_function: Option<String>,
    previous_cached_kind: Option<CacheKind>,
) {
    visitor.cached_function = previous_cached_function;
    visitor.cached_kind = previous_cached_kind;
}
