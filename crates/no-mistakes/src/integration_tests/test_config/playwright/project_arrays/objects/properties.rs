use super::{shared, unwrap_ts_wrappers, Ctx, Options};
use crate::codebase::playwright_facts::test_patterns::Patterns;
use crate::integration_tests::test_config::deadlines;
use anyhow::Result;
use no_mistakes_playwright::playwright_config::{
    project_use_urls, spread_omits_key, supplied_urls, BrowserSetting,
};
use oxc_ast::ast::{Expression, SpreadElement};
use std::collections::BTreeSet;

mod browser;
mod merge;
pub(super) use browser::unreadable;
use browser::unreadable_with;
pub(super) use merge::merge_options;

fn is_undefined(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    value.is_void()
        || (value.is_undefined()
            && !ctx.reassigned.contains("undefined")
            && !ctx.bindings.contains_key("undefined")
            && !ctx.imports.contains_key("undefined")
            && !ctx.functions.contains_key("undefined"))
}

pub(super) fn merge_property(
    options: &mut Options,
    name: Option<&str>,
    value: &Expression<'_>,
    property_start: u32,
    ctx: &mut Ctx<'_, '_>,
) -> Result<()> {
    match name {
        Some("timeout") => options.deadlines.case = Some(deadlines::declaration(value, ctx.path)),
        Some("use") => {
            browser::merge_use(options, value, ctx);
            return Ok(());
        }
        Some("baseURL") | Some("testIdAttribute") => {
            browser::merge_direct(options, name.unwrap_or_default(), value, ctx);
            return Ok(());
        }
        _ => {}
    }
    let value = unwrap_ts_wrappers(shared::expression_value(value, &ctx.bindings));
    match name {
        Some("name") => {
            options.name = shared::optional_string(value, ctx.source);
            options.name_unresolved = options.name.is_none();
        }
        Some("dependencies") => {
            options.dependencies = Some(match value {
                Expression::ArrayExpression(array) => array
                    .elements
                    .iter()
                    .map(|item| {
                        let value = shared::expression_value(item.as_expression()?, &ctx.bindings);
                        shared::optional_string(unwrap_ts_wrappers(value), ctx.source)
                    })
                    .collect(),
                _ => vec![None],
            });
        }
        Some("testDir") => {
            // A later spread or declaration can replace an unreadable directory.
            options.directory_accessor = None;
            // Only imported modules are in the active import stack. A local
            // dynamic testDir must still give the caller its strict diagnostic.
            options.directory_unknown = ctx.seen.contains(ctx.path)
                && matches!(value, Expression::Identifier(id) if ctx.reassigned.contains(id.name.as_str()));
            let directory = shared::required_string(value, ctx.source, "testDir");
            options.directory_error = directory.as_ref().err().map(ToString::to_string);
            options.test_dir = directory.ok();
        }
        Some("testMatch") => {
            options.test_match_defined = true;
            options.test_match = (!is_undefined(value, ctx))
                .then(|| Patterns::parse(value, ctx.source, ctx.path, "testMatch", property_start));
        }
        Some("testIgnore") => {
            options.test_ignore_defined = true;
            options.test_ignore = (!is_undefined(value, ctx)).then(|| {
                Patterns::parse(value, ctx.source, ctx.path, "testIgnore", property_start)
            });
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn obscure_selection(options: &mut Options, ctx: &Ctx<'_, '_>, span: oxc_span::Span) {
    options.name_unresolved = true;
    options.dependencies = Some(vec![None]);
    obscure_browser_settings(options, ctx, span, |_| false, None);
    obscure_test_files(options, ctx, span);
}

/// Hides what a spread can define. The names of its keys decide the browser
/// settings. The files to run need values that are plain reads too.
pub(super) fn obscure_by_spread<'a>(
    options: &mut Options,
    ctx: &Ctx<'a, '_>,
    spread: &'a SpreadElement<'a>,
) {
    let omits = |key: &str| project_spread_omits(&spread.argument, key, ctx);
    if !omits("name") {
        options.name_unresolved = true;
    }
    if !omits("dependencies") {
        options.dependencies = Some(vec![None]);
    }
    obscure_browser_settings(options, ctx, spread.span, omits, Some(&spread.argument));
    obscure_test_files(options, ctx, spread.span);
}

/// Whether spreading `expression` into a project cannot define `key`.
fn project_spread_omits<'a>(expression: &'a Expression<'a>, key: &str, ctx: &Ctx<'a, '_>) -> bool {
    let mut written = ctx.reassigned.clone();
    if let Some(module) = ctx.module {
        written.extend(module.reassigned.iter().cloned());
    }
    let mut seen = BTreeSet::new();
    let devices = browser::device_names(ctx);
    spread_omits_key(
        expression,
        key,
        &ctx.bindings,
        &written,
        &devices,
        true,
        &mut seen,
    )
}

fn extend_unknown_urls(prev: Option<&BrowserSetting>, urls: &mut Vec<String>) {
    match prev {
        Some(BrowserSetting::Override(Some(url))) => urls.push(url.clone()),
        Some(BrowserSetting::Unknown(reading)) => urls.extend(reading.written_urls.iter().cloned()),
        _ => return,
    }
    urls.sort();
    urls.dedup();
}

fn obscure_browser_settings<'a>(
    options: &mut Options,
    ctx: &Ctx<'a, '_>,
    span: oxc_span::Span,
    omits: impl Fn(&str) -> bool,
    spread: Option<&'a Expression<'a>>,
) {
    let offset = span.start as usize;
    // A spread that supplies the whole `use` keeps the origins it spells out
    // recorded, so a spec with that absolute URL does not lose its match
    // without a warning. The same holds for a direct `baseURL` key inside the
    // spread.
    if !omits("use") {
        let mut base_urls = spread.map_or_else(Vec::new, |argument| {
            project_use_urls(argument, "baseURL", &ctx.bindings)
        });
        extend_unknown_urls(options.browser_use.as_ref().map(|(b, _)| b), &mut base_urls);
        let id_urls = spread.map_or_else(Vec::new, |argument| {
            project_use_urls(argument, "testIdAttribute", &ctx.bindings)
        });
        options.storage_state.obscure(options.browser_use.is_some());
        options.browser_use = Some((
            unreadable_with("baseURL", ctx, offset, base_urls),
            unreadable_with("testIdAttribute", ctx, offset, id_urls),
        ));
    }
    if !omits("baseURL") {
        let mut urls = spread.map_or_else(Vec::new, |argument| {
            supplied_urls(argument, "baseURL", &ctx.bindings)
        });
        extend_unknown_urls(options.base_url.as_ref(), &mut urls);
        options.base_url = Some(unreadable_with("baseURL", ctx, offset, urls));
    }
    if !omits("testIdAttribute") {
        options.test_id_attribute = Some(unreadable("testIdAttribute", ctx, offset));
    }
}

fn obscure_test_files(options: &mut Options, ctx: &Ctx<'_, '_>, span: oxc_span::Span) {
    // An opaque spread cannot prove that an earlier invalid directory was replaced.
    options.directory_unknown = true;
    options.test_match = Some(Patterns::opaque_spread(
        span,
        ctx.source,
        ctx.path,
        "testMatch",
    ));
    options.test_ignore = Some(Patterns::opaque_spread(
        span,
        ctx.source,
        ctx.path,
        "testIgnore",
    ));
}
