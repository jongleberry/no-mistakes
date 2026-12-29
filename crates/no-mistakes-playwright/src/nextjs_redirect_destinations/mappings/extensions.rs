use super::Program;

/// Match the entire suffix, including any dots in a configured page extension.
pub fn accepts_page_extension(program: &Program<'_>, extension: &str) -> Option<bool> {
    use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
    use oxc_ast::ast::Expression;
    let config = super::export::exported(program)?;
    for item in config.properties.iter().rev() {
        if item.key()?.static_name()?.as_str()? != "pageExtensions" {
            continue;
        }
        let Expression::ArrayExpression(list) = unwrap_ts_wrappers(&item.as_property()?.value)
        else {
            return None;
        };
        let mut found = false;
        for element in &list.elements {
            let Expression::StringLiteral(value) = unwrap_ts_wrappers(element.as_expression()?)
            else {
                return None;
            };
            found |= value.value == extension;
        }
        return Some(found);
    }
    Some(false)
}
