use oxc_ast::ast::{Expression, ObjectExpression};

// A spread may leave the last explicit setting intact.
pub(super) fn scan_settings<'a>(
    object: &'a ObjectExpression<'a>,
    key: &str,
    spread: impl Fn(&'a Expression<'a>) -> Vec<String>,
    direct: impl Fn(&'a Expression<'a>) -> Vec<String>,
) -> Vec<String> {
    use oxc_ast::ast::ObjectPropertyKind::{ObjectProperty, SpreadProperty};
    let mut urls = std::collections::BTreeSet::new();
    for property in object.properties.iter().rev() {
        match property {
            SpreadProperty(p) => urls.extend(spread(&p.argument)),
            ObjectProperty(p) if crate::ast::property_key_name(&p.key).as_deref() == Some(key) => {
                urls.extend(direct(&p.value));
                break;
            }
            _ => {}
        }
    }
    urls.into_iter().collect()
}
