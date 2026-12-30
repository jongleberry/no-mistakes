//! Specifier extraction and non-component template filtering for `import()` / `require()`.

use no_mistakes_core::ast::js_literal;
use oxc_ast::ast::Expression;

/// Asset and content extensions (MDX included) whose template loads are not reported.
const NON_COMPONENT_EXTENSIONS: &[&str] = &[
    "json", "json5", "jsonc", "css", "scss", "sass", "less", "styl", "svg", "png", "jpg", "jpeg",
    "gif", "webp", "avif", "ico", "bmp", "txt", "md", "mdx", "po", "wasm", "woff", "woff2", "ttf",
    "otf", "eot", "mp3", "wav", "ogg", "mp4", "webm", "pdf", "yaml", "yml", "toml", "xml", "csv",
    "graphql", "gql", "sql",
];

pub(super) fn import_specifier(source: &Expression<'_>) -> Option<String> {
    match source.get_inner_expression() {
        Expression::StringLiteral(source) => Some(js_literal(source).into_owned()),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => template
            .quasis
            .first()
            .and_then(|quasi| quasi.value.cooked)
            .map(|cooked| cooked.display().to_string()),
        _ => None,
    }
}

/// True when a template specifier ends with a known non-component extension (ignoring `?`/`#`).
pub(super) fn is_non_component_template(source: &Expression<'_>) -> bool {
    let Expression::TemplateLiteral(template) = source.get_inner_expression() else {
        return false;
    };
    let Some(last) = template
        .quasis
        .last()
        .and_then(|quasi| quasi.value.cooked)
        .map(|cooked| cooked.display().to_string())
    else {
        return false;
    };
    let stripped = last.split(['?', '#']).next().unwrap_or(&last);
    let tail = stripped.rsplit('/').next().unwrap_or(stripped);
    let Some((_, ext)) = tail.rsplit_once('.') else {
        return false;
    };
    let lower = ext.to_ascii_lowercase();
    NON_COMPONENT_EXTENSIONS.contains(&lower.as_str())
}

/// The literal leading text of a template specifier, when non-empty.
pub(super) fn template_prefix(source: &Expression<'_>) -> Option<String> {
    let Expression::TemplateLiteral(template) = source.get_inner_expression() else {
        return None;
    };
    let prefix = template.quasis.first()?.value.cooked?.display().to_string();
    (!prefix.is_empty()).then_some(prefix)
}
