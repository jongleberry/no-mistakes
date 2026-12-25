use crate::fetch::types::UrlExtraction;
use crate::fetch_method::{
    resolve_fetch_input, ConstRequestUrl, FetchMethodEnv, ResolvedFetchInput,
};
use no_mistakes_ts_facts::ast;
use oxc_ast::ast::Argument;
use oxc_span::GetSpan;

fn dynamic_url(path: &str, raw_path: String) -> UrlExtraction {
    UrlExtraction {
        path: path.to_string(),
        raw_path,
        is_dynamic: true,
        is_unsupported: true,
    }
}

pub fn extract_direct_fetch_url<'a>(
    arguments: &'a [Argument<'a>],
    source: &'a str,
    fetch_env: &FetchMethodEnv<'_, 'a>,
) -> UrlExtraction {
    match resolve_fetch_input(arguments, source, fetch_env) {
        None => dynamic_url("unknown", "unknown".to_string()),
        Some(ResolvedFetchInput::Argument(arg)) => extract_url_from_argument(arg, source),
        Some(ResolvedFetchInput::EmptyRequest { raw_source }) => dynamic_url("dynamic", raw_source),
        Some(ResolvedFetchInput::ConstRequest { url, raw_ident }) => match url {
            Some(ConstRequestUrl::Literal(path)) => UrlExtraction {
                raw_path: path.clone(),
                path,
                is_dynamic: false,
                is_unsupported: false,
            },
            Some(ConstRequestUrl::Template {
                text,
                raw_source,
                has_expressions,
                ..
            }) => UrlExtraction {
                path: text,
                raw_path: raw_source,
                is_dynamic: has_expressions,
                is_unsupported: has_expressions,
            },
            Some(ConstRequestUrl::LocalOriginUrl(_)) | None => {
                dynamic_url("dynamic", raw_ident.to_string())
            }
        },
    }
}

pub fn extract_url_from_argument(arg: &Argument, source: &str) -> UrlExtraction {
    match arg {
        Argument::StringLiteral(s) => UrlExtraction {
            path: no_mistakes_ts_facts::ast::js_literal(s).into_owned(),
            raw_path: no_mistakes_ts_facts::ast::js_literal(s).into_owned(),
            is_dynamic: false,
            is_unsupported: false,
        },
        Argument::TemplateLiteral(t) => {
            let is_dynamic = !t.expressions.is_empty();
            UrlExtraction {
                path: ast::template_literal_text(t, source),
                raw_path: source_text(t.span().start as usize, t.span().end as usize, source)
                    .unwrap_or_else(|| "dynamic".to_string()),
                is_dynamic,
                is_unsupported: is_dynamic,
            }
        }
        _ => UrlExtraction {
            path: "dynamic".to_string(),
            raw_path: source_text(arg.span().start as usize, arg.span().end as usize, source)
                .unwrap_or_else(|| "dynamic".to_string()),
            is_dynamic: true,
            is_unsupported: true,
        },
    }
}

pub fn source_text(start: usize, end: usize, source: &str) -> Option<String> {
    if start > end || end > source.len() {
        return None;
    }

    if !source.is_char_boundary(start) || !source.is_char_boundary(end) {
        return None;
    }

    Some(source[start..end].trim().to_string())
}
