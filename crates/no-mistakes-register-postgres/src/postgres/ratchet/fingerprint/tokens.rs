use super::literals::LiteralValues;
use no_mistakes_core::ast::TokenKind as Kind;

pub(super) fn canonical_js_token(
    kind: Kind,
    text: &str,
    start: u32,
    literals: &LiteralValues<'_>,
) -> String {
    let inner = match kind {
        Kind::Str | Kind::NoSubstitutionTemplate => text.get(1..text.len().saturating_sub(1)),
        Kind::TemplateHead | Kind::TemplateMiddle => text.get(1..text.len().saturating_sub(2)),
        Kind::TemplateTail => text.get(1..text.len().saturating_sub(1)),
        _ => None,
    };
    let inner = inner.map(|inner| literals.text.get(&start).copied().unwrap_or(inner));
    if let Some(sql) = literals.sql_parts.get(&start) {
        if matches!(kind, Kind::Str | Kind::NoSubstitutionTemplate) {
            return format!("sql:{sql}");
        }
        return format!("{kind:?}:{sql}");
    }
    inner.map_or_else(|| text.to_owned(), |inner| format!("{kind:?}:{inner}"))
}
