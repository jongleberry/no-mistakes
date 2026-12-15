struct TdzCollector<'a, 'b> {
    saw_this: bool,
    spans: &'b mut Vec<oxc_span::Span>,
    names: &'b mut FxHashSet<&'a str>,
}

impl<'a> TdzCollector<'a, '_> {
    fn taint_node(&mut self, span: oxc_span::Span, visit: impl FnOnce(&mut RefCollector<'a, '_>)) {
        self.spans.push(span);
        self.saw_this |= collect_refs_with(self.names, visit);
    }

    fn taint_expr(&mut self, expression: &'a Expression<'a>) {
        self.taint_node(expression.span(), |v| v.visit_expression(expression));
    }

    fn visit_statement(
        &mut self,
        statement: &'a Statement<'a>,
        local_vars: &FxHashSet<&str>,
        decl_start: u32,
    ) {
        if statement_function_decl(statement).is_some() || is_non_runtime_statement(statement) {
            return;
        }
        if let Some(class) = statement_class_decl(statement) {
            return self.visit_class(class);
        }
        if let Some(decl) = statement_var_decl(statement) {
            for d in decl.declarations.iter().take_while(|d| d.span.start < decl_start) {
                if binding_identifier_name(&d.id).is_some() {
                    if let Some(init) = &d.init {
                        self.visit_expr(init);
                    }
                } else {
                    self.taint_node(d.span, |v| v.visit_variable_declarator(d));
                }
            }
            return;
        }
        match statement {
            Statement::ExpressionStatement(expr) => {
                let rhs = local_assign_rhs(&expr.expression, local_vars)
                    .map_or(&expr.expression, |(_, rhs)| rhs);
                self.visit_expr(rhs);
            }
            Statement::ExportDefaultDeclaration(export) => {
                if let Some(expr) = export.declaration.as_expression() {
                    self.visit_expr(expr);
                }
            }
            _ => self.taint_node(statement.span(), |v| v.visit_statement(statement)),
        }
    }

    fn visit_class(&mut self, class: &'a oxc_ast::ast::Class<'a>) {
        use oxc_ast::ast::ClassElement::{MethodDefinition, PropertyDefinition};
        if !class.decorators.is_empty() {
            return self.taint_node(class.span, |v| v.visit_class(class));
        }
        if let Some(heritage) = &class.heritage {
            self.visit_expr(&heritage.expression);
        }
        // Only the built-in name is inert. Exclude overrides (including
        // computed getters), decorators, static blocks and other eager fields.
        let plain_name = class.heritage.is_none() && class.body.body.iter().all(|item| {
            match item {
                MethodDefinition(m) => m.decorators.is_empty() && !m.key.is_computed()
                    && (!m.r#static || m.key.static_name().is_some_and(|key| key.as_str() != Some("name"))),
                PropertyDefinition(p) => p.decorators.is_empty() && !p.key.is_computed()
                    && (!p.r#static || (p.key.static_name().is_some_and(|key| key.as_str() != Some("name"))
                        && matches!(&p.value, Some(Expression::StaticMemberExpression(m))
                            if matches!(m.object, Expression::ThisExpression(_)) && m.property.name == "name"))),
                _ => false,
            }
        });
        let previous = std::mem::take(&mut self.saw_this);
        for element in &class.body.body {
            match element {
                MethodDefinition(m) if m.decorators.is_empty() && m.key.as_expression().is_none() => {}
                PropertyDefinition(p) if p.decorators.is_empty() && p.key.as_expression().is_none() => {
                    if let Some(value) = p.value.as_ref().filter(|_| p.r#static && !plain_name) {
                        self.visit_expr(value);
                    }
                }
                _ => self.taint_node(element.span(), |v| v.visit_class_element(element)),
            }
        }
        // Eager static code can reach methods without naming the class.
        if self.saw_this {
            self.taint_node(class.span, |v| v.visit_class(class));
        }
        self.saw_this = previous;
    }

    fn visit_array(&mut self, array: &'a oxc_ast::ast::ArrayExpression<'a>) {
        for element in &array.elements {
            match element {
                oxc_ast::ast::ArrayExpressionElement::SpreadElement(spread) => {
                    self.taint_expr(&spread.argument);
                }
                other => other.as_expression().iter().for_each(|e| self.visit_expr(e)),
            }
        }
    }

    fn visit_object(&mut self, object: &'a oxc_ast::ast::ObjectExpression<'a>) {
        use oxc_ast::ast::ObjectPropertyKind::{MethodProperty, ObjectProperty, SpreadProperty};
        for property in &object.properties {
            match property {
                ObjectProperty(prop) => {
                    if let Some(key) = prop.key.as_expression() {
                        self.taint_expr(key);
                    }
                    self.visit_expr(&prop.value);
                }
                MethodProperty(method) => {
                    if let Some(key) = method.key.as_expression() {
                        self.taint_expr(key);
                    }
                }
                SpreadProperty(spread) => self.taint_expr(&spread.argument),
            }
        }
    }

    fn visit_expr(&mut self, expression: &'a Expression<'a>) {
        use oxc_ast::ast::UnaryOperator::{LogicalNot, Typeof, Void};
        match crate::syntax_helpers::unwrap_ts_wrappers(expression) {
            Expression::ArrowFunctionExpression(_)
            | Expression::FunctionExpression(_)
            | Expression::NumericLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::BigIntLiteral(_)
            | Expression::RegExpLiteral(_)
            | Expression::Identifier(_) => {}
            Expression::TemplateLiteral(template) if template.expressions.is_empty() => {}
            Expression::ArrayExpression(array) => self.visit_array(array),
            Expression::ObjectExpression(object) => self.visit_object(object),
            Expression::ClassExpression(class) => self.visit_class(class),
            Expression::ConditionalExpression(b) => {
                for expr in [&b.test, &b.consequent, &b.alternate] {
                    self.visit_expr(expr);
                }
            }
            Expression::LogicalExpression(l) => {
                self.visit_expr(&l.left);
                self.visit_expr(&l.right);
            }
            Expression::SequenceExpression(s) => s.expressions.iter().for_each(|e| self.visit_expr(e)),
            Expression::UnaryExpression(u) if matches!(u.operator, Typeof | LogicalNot | Void) => {
                self.visit_expr(&u.argument);
            }
            other => self.taint_expr(other),
        }
    }
}

fn is_non_runtime_statement(statement: &Statement<'_>) -> bool {
    matches!(
        statement,
        Statement::ImportDeclaration(_)
            | Statement::EmptyStatement(_)
            | Statement::TSTypeAliasDeclaration(_)
            | Statement::TSInterfaceDeclaration(_)
            | Statement::ExportNamedDeclaration(_)
            | Statement::ExportFromDeclaration(_)
            | Statement::ExportAllDeclaration(_)
    ) || matches!(
        statement,
        Statement::ExportDeclaration(e)
            if matches!(e.declaration, Declaration::TSTypeAliasDeclaration(_) | Declaration::TSInterfaceDeclaration(_))
    )
}

fn local_assign_rhs<'a>(
    expression: &'a Expression<'a>,
    local_vars: &FxHashSet<&str>,
) -> Option<(&'a str, &'a Expression<'a>)> {
    let Expression::AssignmentExpression(a) = crate::syntax_helpers::unwrap_ts_wrappers(expression)
    else {
        return None;
    };
    let oxc_ast::ast::AssignmentTarget::AssignmentTargetIdentifier(target) = &a.left else {
        return None;
    };
    (a.operator == oxc_ast::ast::AssignmentOperator::Assign
        && local_vars.contains(target.name.as_str()))
    .then_some((target.name.as_str(), &a.right))
}

include!("extract_bounded_sql_tags_refs.rs");
