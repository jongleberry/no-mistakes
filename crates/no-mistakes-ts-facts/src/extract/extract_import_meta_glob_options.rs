/// The `import.meta.glob` options that change which files Vite imports.
#[derive(Default)]
struct GlobOptions {
    eager: bool,
    exhaustive: bool,
    base: Option<String>,
}

/// Applies an options object the way JavaScript evaluates it: properties in
/// source order, an inline object spread in place, a later value replacing an
/// earlier one. `None` means a property or spread that cannot be read.
fn apply_glob_options(object: &ObjectExpression<'_>, options: &mut GlobOptions) -> Option<()> {
    use oxc_ast::ast::ObjectPropertyKind;
    for property in &object.properties {
        match property {
            ObjectPropertyKind::SpreadProperty(spread) => {
                let Expression::ObjectExpression(inner) = spread.argument.get_inner_expression()
                else {
                    return None;
                };
                apply_glob_options(inner, options)?;
            }
            // Vite cannot parse a function in the options, so it rejects the call.
            ObjectPropertyKind::MethodProperty(_) => return None,
            ObjectPropertyKind::ObjectProperty(prop) => {
                let key = prop.key.static_name()?;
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

fn boolean_option(value: &Expression<'_>) -> Option<bool> {
    match value {
        Expression::BooleanLiteral(flag) => Some(flag.value),
        _ => None,
    }
}
