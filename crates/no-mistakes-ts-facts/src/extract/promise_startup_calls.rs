fn awaited_module(expr: &Expression<'_>) -> Option<String> {
    let Expression::AwaitExpression(wait) = expr else {
        return None;
    };
    literal_import_module(&wait.argument)
}

fn literal_import_module(expr: &Expression<'_>) -> Option<String> {
    let Expression::ImportExpression(import) = expr else {
        return None;
    };
    if import.options.is_some() {
        return None;
    }
    static_import_specifier(&import.source)
}

// Keep the broad execution fallback for expressions with unknown effects.
// Import evaluation itself is handled by the ordered runtime load edges.
fn passive_startup(stmt: &Statement<'_>) -> bool {
    match stmt {
        Statement::VariableDeclaration(decl) if decl.kind == VariableDeclarationKind::Const => {
            decl.declarations.iter().all(|item| {
                item.init.as_ref().and_then(awaited_module).is_some()
                    && match &item.id {
                        BindingPattern::BindingIdentifier(_) => true,
                        BindingPattern::ObjectPattern(obj) => {
                            obj.rest.is_none()
                                && obj.properties.iter().all(|p| {
                                    !p.key.is_computed()
                                        && matches!(p.value, BindingPattern::BindingIdentifier(_))
                                })
                        }
                        _ => false,
                    }
            })
        }
        Statement::ExpressionStatement(stmt) => match &stmt.expression {
            Expression::CallExpression(call) => {
                matches!(&call.callee, Expression::StaticMemberExpression(member)
                    if member.property.name == "log" && matches!(&member.object,
                        Expression::Identifier(id) if id.name == "console"))
                    && call.arguments.iter().all(|arg| {
                        matches!(
                            arg.as_expression(),
                            Some(
                                Expression::StringLiteral(_)
                                    | Expression::NumericLiteral(_)
                                    | Expression::BooleanLiteral(_)
                            )
                        )
                    })
            }
            expr => awaited_module(expr).is_some(),
        },
        _ => false,
    }
}

fn collect_startup_import_calls(program: &Program<'_>, out: &mut Vec<(String, String, u32)>) {
    let mut imports = std::collections::BTreeMap::new();
    for statement in &program.body {
        match statement {
            Statement::VariableDeclaration(decl) if decl.kind == VariableDeclarationKind::Const => {
                for item in &decl.declarations {
                    let BindingPattern::ObjectPattern(obj) = &item.id else {
                        continue;
                    };
                    let Some(spec) = item.init.as_ref().and_then(awaited_module) else {
                        continue;
                    };
                    for prop in &obj.properties {
                        let BindingPattern::BindingIdentifier(id) = &prop.value else {
                            continue;
                        };
                        if !prop.key.is_computed() {
                            if let Some(key) = prop
                                .key
                                .static_name()
                                .and_then(|key| key.as_str().map(str::to_owned))
                            {
                                imports.insert(id.name.to_string(), (spec.clone(), key));
                            }
                        }
                    }
                }
            }
            Statement::ExpressionStatement(stmt) => {
                let Expression::CallExpression(call) = &stmt.expression else {
                    continue;
                };
                let Expression::Identifier(id) = &call.callee else {
                    continue;
                };
                if let Some((spec, key)) = imports.get(id.name.as_str()) {
                    out.push((spec.clone(), key.clone(), call.span.end));
                }
            }
            _ => {}
        }
    }
}

// A registry's own Promise.resolve lookup does not invoke its installer.
// Keep calls with computed arguments or executable fallbacks opaque.
fn passive_promise_fallback(
    logical: &oxc_ast::ast::LogicalExpression<'_>,
    arrows: &FxHashSet<&str>,
) -> bool {
    let Expression::CallExpression(call) = &logical.left else {
        return false;
    };
    logical.operator == oxc_syntax::operator::LogicalOperator::Coalesce
        && matches!(&call.callee, Expression::StaticMemberExpression(member)
            if member.property.name == "resolve" && matches!(&member.object,
                Expression::Identifier(id) if id.name == "Promise"))
        && call
            .arguments
            .iter()
            .all(|arg| matches!(arg.as_expression(), Some(Expression::Identifier(id)) if arrows.contains(id.name.as_str())))
        && matches!(
            &logical.right.get_inner_expression(),
            Expression::ArrowFunctionExpression(_)
        )
}


// Promise resolution reads then synchronously. Only a fresh local arrow in
// an otherwise passive module rules out an argument with an executable getter.
fn startup_arrows<'a>(program: &'a Program<'_>) -> FxHashSet<&'a str> {
    let mut arrows = FxHashSet::default();
    for statement in &program.body {
        let Some(decl) = startup_declaration(statement) else { continue };
        if decl.kind == VariableDeclarationKind::Const {
            for item in &decl.declarations {
                if let (BindingPattern::BindingIdentifier(id), Some(Expression::ArrowFunctionExpression(_))) =
                    (&item.id, &item.init)
                {
                    arrows.insert(id.name.as_str());
                }
            }
        }
    }
    arrows
}

fn startup_declaration<'a, 'b>(stmt: &'a Statement<'b>) -> Option<&'a VariableDeclaration<'b>> {
    match stmt {
        Statement::VariableDeclaration(decl) => Some(decl),
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::VariableDeclaration(decl) => Some(decl),
            _ => None,
        },
        _ => None,
    }
}

fn passive_registry(stmt: &Statement<'_>, arrows: &FxHashSet<&str>) -> bool {
    let Some(decl) = startup_declaration(stmt) else { return false };
    decl.kind == VariableDeclarationKind::Const && decl.declarations.iter().all(|item| {
        matches!(item.id, BindingPattern::BindingIdentifier(_)) &&
        matches!(&item.init, Some(Expression::ObjectExpression(obj)) if obj.properties.iter().all(|prop| {
            matches!(prop, ObjectPropertyKind::ObjectProperty(p) if !p.key.is_computed() &&
                (is_pure_initializer(&p.value) || matches!(&p.value, Expression::LogicalExpression(expr)
                    if passive_promise_fallback(expr, arrows))))
        }))
    })
}
