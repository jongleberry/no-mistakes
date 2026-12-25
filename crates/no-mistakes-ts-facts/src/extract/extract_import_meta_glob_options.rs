/// The `import.meta.glob` options that change which files Vite imports.
#[derive(Default)]
struct GlobOptions {
    eager: bool,
    exhaustive: bool,
    base: Option<String>,
    import_name: Option<String>,
    /// An option the analyzer does not model: a key that is not a plain name,
    /// an option Vite does not know, or `caseSensitive: false`. The call keeps
    /// the files its patterns match and is also computed.
    uncertain: bool,
    /// True when `as` or `query` loads text or an asset URL (`raw` / `url`).
    asset_query: bool,
    /// What to show for a `base` whose value is not a literal.
    unreadable_base: Option<String>,
}

/// Applies an options object the way JavaScript evaluates it: properties in
/// source order, an inline object spread in place, a later value replacing an
/// earlier one. `None` means a value or spread that cannot be read; Vite
/// accepts only literals here.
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
                    options.uncertain = true;
                    options.asset_query = false;
                    continue;
                };
                let value = prop.value.get_inner_expression();
                match key.as_str() {
                    Some("eager") => options.eager = boolean_option(value)?,
                    Some("exhaustive") => options.exhaustive = boolean_option(value)?,
                    Some("caseSensitive") => options.uncertain |= !boolean_option(value)?,
                    Some("base") => {
                        // Vite treats an empty base as no base.
                        let Some(base) = static_import_specifier(value) else {
                            options.unreadable_base = Some(computed_import_specifier(value));
                            return None;
                        };
                        options.base = Some(base).filter(|base| !base.is_empty());
                    }
                    Some("as") => {
                        let kind = static_import_specifier(value)?;
                        options.asset_query = matches!(kind.as_str(), "raw" | "url");
                    }
                    Some("import") => {
                        // Vite treats an empty name as no name: the whole module.
                        let name = static_import_specifier(value)?;
                        options.import_name = Some(name).filter(|name| !name.is_empty());
                    }
                    Some("query") => {
                        if let Some(query) = static_import_specifier(value) {
                            options.asset_query = query_loads_asset(&query);
                        } else if literal_query(value) {
                            options.asset_query = object_query_loads_asset(value);
                        } else {
                            return None;
                        }
                    }
                    // Vite rejects an unknown key, but a literal value changes nothing.
                    _ => {
                        if !is_literal(value) {
                            return None;
                        }
                        options.uncertain = true;
                    }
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

/// `query: { key: "text" | number | boolean }`, the object form Vite accepts.
fn literal_query(value: &Expression<'_>) -> bool {
    let Expression::ObjectExpression(object) = value else {
        return false;
    };
    object.properties.iter().all(|property| match property {
        oxc_ast::ast::ObjectPropertyKind::ObjectProperty(prop) => {
            prop.key.static_name().is_some()
                && matches!(
                    prop.value.get_inner_expression(),
                    Expression::StringLiteral(_)
                        | Expression::NumericLiteral(_)
                        | Expression::BooleanLiteral(_)
                )
        }
        _ => false,
    })
}

fn query_loads_asset(query: &str) -> bool {
    query
        .trim_start_matches('?')
        .split('&')
        .any(|part| matches!(part.split('=').next(), Some("raw" | "url")))
}

fn object_query_loads_asset(value: &Expression<'_>) -> bool {
    let Expression::ObjectExpression(object) = value else {
        return false;
    };
    object.properties.iter().any(|property| {
        matches!(property, oxc_ast::ast::ObjectPropertyKind::ObjectProperty(prop)
            if prop.key.static_name().is_some_and(|name| matches!(name.as_str(), Some("raw" | "url")))
                && !matches!(prop.value.get_inner_expression(), Expression::BooleanLiteral(flag) if !flag.value))
    })
}

/// A value that needs no evaluation: a literal, or an array or object of them.
fn is_literal(value: &Expression<'_>) -> bool {
    match value.get_inner_expression() {
        Expression::StringLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_) => true,
        Expression::TemplateLiteral(template) => template.expressions.is_empty(),
        Expression::ArrayExpression(array) => array
            .elements
            .iter()
            .all(|item| item.as_expression().is_some_and(is_literal)),
        Expression::ObjectExpression(object) => object.properties.iter().all(|property| {
            matches!(property, oxc_ast::ast::ObjectPropertyKind::ObjectProperty(prop)
                if prop.key.static_name().is_some() && is_literal(&prop.value))
        }),
        _ => false,
    }
}
