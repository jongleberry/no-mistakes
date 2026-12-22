/// The `import.meta.glob` options that change which files Vite imports.
#[derive(Default)]
struct GlobOptions {
    eager: bool,
    exhaustive: bool,
    base: Option<String>,
    /// A key that is not a plain name could be `base`, `eager` or `exhaustive`.
    unreadable_key: bool,
}

/// Applies an options object the way JavaScript evaluates it: properties in
/// source order, an inline object spread in place, a later value replacing an
/// earlier one. `None` means a value or spread that cannot be read.
fn apply_glob_options(object: &ObjectExpression<'_>, options: &mut GlobOptions) -> Option<()> {
    use oxc_ast::ast::ObjectPropertyKind;
    for property in &object.properties {
        match property {
            ObjectPropertyKind::SpreadProperty(spread) => {
                match spread.argument.get_inner_expression() {
                    Expression::ObjectExpression(inner) => apply_glob_options(inner, options)?,
                    // Spreading `null` or `undefined` adds no property.
                    Expression::NullLiteral(_) => {}
                    Expression::Identifier(name) if name.name == "undefined" => {}
                    _ => return None,
                }
            }
            // Vite cannot parse a function in the options, so it rejects the call.
            ObjectPropertyKind::MethodProperty(_) => return None,
            ObjectPropertyKind::ObjectProperty(prop) => {
                let Some(key) = prop.key.static_name() else {
                    options.unreadable_key = true;
                    continue;
                };
                let value = prop.value.get_inner_expression();
                match key.as_str() {
                    Some("eager") => options.eager = boolean_option(value)?,
                    Some("exhaustive") => options.exhaustive = boolean_option(value)?,
                    Some("base") => {
                        // Vite treats an empty base as no base.
                        options.base =
                            Some(static_import_specifier(value)?).filter(|base| !base.is_empty());
                    }
                    _ => {}
                }
            }
        }
    }
    Some(())
}

/// A boolean literal, or `!0` / `!1` (as minifiers write them).
fn boolean_option(value: &Expression<'_>) -> Option<bool> {
    match value {
        Expression::BooleanLiteral(flag) => Some(flag.value),
        Expression::UnaryExpression(unary)
            if unary.operator == oxc_ast::ast::UnaryOperator::LogicalNot =>
        {
            match unary.argument.get_inner_expression() {
                Expression::NumericLiteral(number) => Some(number.value == 0.0),
                _ => None,
            }
        }
        _ => None,
    }
}
