use super::Program;

/// Match the entire suffix, including any dots in a configured page extension.
pub fn accepts_page_extension(program: &Program<'_>, extension: &str) -> bool {
    use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
    use oxc_ast::ast::{Expression, ObjectPropertyKind};
    let Some(config) = super::export::exported(program) else {
        return false;
    };
    for item in config.properties.iter().rev() {
        let ObjectPropertyKind::ObjectProperty(property) = item else {
            if matches!(item, ObjectPropertyKind::SpreadProperty(_)) {
                return false;
            }
            continue;
        };
        if property
            .key
            .static_name()
            .as_ref()
            .and_then(|key| key.as_str())
            != Some("pageExtensions")
        {
            continue;
        }
        let Expression::ArrayExpression(list) = unwrap_ts_wrappers(&property.value) else {
            return false;
        };
        return list.elements.iter().filter_map(|element| element.as_expression()).any(|entry| {
            matches!(unwrap_ts_wrappers(entry), Expression::StringLiteral(value) if value.value == extension)
        });
    }
    false
}
