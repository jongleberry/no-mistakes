fn awaited_module(expr: &Expression<'_>) -> Option<String> {
    let Expression::AwaitExpression(wait) = expr else {
        return None;
    };
    let Expression::ImportExpression(import) = &wait.argument else {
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
fn passive_promise_fallback(logical: &oxc_ast::ast::LogicalExpression<'_>) -> bool {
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
            .all(|arg| matches!(arg.as_expression(), Some(Expression::Identifier(_))))
        && matches!(
            &logical.right.get_inner_expression(),
            Expression::ArrowFunctionExpression(_)
        )
}
