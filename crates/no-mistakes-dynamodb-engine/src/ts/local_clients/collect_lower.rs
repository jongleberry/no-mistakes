impl Collector<'_> {
    fn lower_factory_body(
        &self,
        expr: Option<&Expression<'_>>,
        block: Option<&FunctionBody<'_>>,
    ) -> (Option<ClientIr>, MentionSet) {
        let mut mentions = MentionSet::default();
        let ret = if let Some(e) = expr {
            mentions = collect_expr_mentions(e, self.imports, self.bindings);
            (!is_branching_expr(e)).then(|| lower_expr(e, self.imports, self.bindings))
        } else if let Some(b) = block {
            for stmt in &b.statements {
                mentions.merge(collect_stmt_mentions(stmt, self.imports, self.bindings));
            }
            linear_return_expr(b)
                .filter(|e| !is_branching_expr(e))
                .map(|e| lower_expr(e, self.imports, self.bindings))
        } else {
            None
        };
        (ret, mentions)
    }

    fn lower_map_init(
        &self,
        new: &oxc_ast::ast::NewExpression<'_>,
    ) -> (bool, Vec<ClientIr>, MentionSet) {
        let mut init_ok = new.arguments.len() <= 1
            && !matches!(new.arguments.first(), Some(Argument::SpreadElement(_)));
        let mut init_values = Vec::new();
        let mut init_mentions = MentionSet::default();
        if let Some(arg) = new.arguments.first().and_then(Argument::as_expression) {
            match unwrap_keep_non_null(arg) {
                Expression::NullLiteral(_) => {}
                e if is_global_undefined(e, self.bindings) => {}
                Expression::ArrayExpression(arr) => {
                    for el in &arr.elements {
                        let Some(val) = map_entry_value(el) else {
                            init_ok = false;
                            if let Some(e) = el.as_expression() {
                                init_mentions.merge(collect_expr_mentions(
                                    e,
                                    self.imports,
                                    self.bindings,
                                ));
                            }
                            continue;
                        };
                        init_mentions.merge(collect_expr_mentions(val, self.imports, self.bindings));
                        init_values.push(lower_expr(val, self.imports, self.bindings));
                    }
                }
                other => {
                    init_ok = false;
                    init_mentions = collect_expr_mentions(other, self.imports, self.bindings);
                }
            }
        }
        (init_ok, init_values, init_mentions)
    }

    fn lower_object_props(&self, obj: Option<&ObjectExpression<'_>>) -> Vec<ObjInitProp> {
        let Some(obj) = obj else { return Vec::new() };
        let mut out = Vec::new();
        for prop in &obj.properties {
            match prop {
                ObjectPropertyKind::SpreadProperty(sp) => {
                    out.push(ObjInitProp::Spread(collect_expr_mentions(
                        &sp.argument,
                        self.imports,
                        self.bindings,
                    )));
                }
                ObjectPropertyKind::MethodProperty(m) => {
                    out.push(ObjInitProp::Method(prop_key_name(&m.key)));
                }
                ObjectPropertyKind::ObjectProperty(p) => {
                    out.push(ObjInitProp::Data {
                        key: prop_key_name(&p.key),
                        value: lower_expr(&p.value, self.imports, self.bindings),
                        mentions: collect_expr_mentions(&p.value, self.imports, self.bindings),
                    });
                }
            }
        }
        out
    }

    fn record_export_decl(&mut self, exp: &oxc_ast::ast::ExportDeclaration<'_>) {
        match &exp.declaration {
            Declaration::VariableDeclaration(var) => {
                for id in var
                    .declarations
                    .iter()
                    .flat_map(|d| d.id.get_binding_identifiers())
                {
                    self.exported.insert(self.bid(id.span.start));
                }
            }
            Declaration::FunctionDeclaration(f) => {
                if let Some(id) = &f.id {
                    self.exported.insert(self.bid(id.span.start));
                }
            }
            Declaration::ClassDeclaration(c) => {
                if let Some(id) = &c.id {
                    self.exported.insert(self.bid(id.span.start));
                }
            }
            _ => {}
        }
    }
}

fn map_entry_value<'a>(el: &'a ArrayExpressionElement<'a>) -> Option<&'a Expression<'a>> {
    let Expression::ArrayExpression(pair) = unwrap_keep_non_null(el.as_expression()?) else {
        return None;
    };
    if pair.elements.len() != 2
        || matches!(pair.elements[0], ArrayExpressionElement::SpreadElement(_))
    {
        return None;
    }
    pair.elements[1].as_expression()
}

fn is_branching_expr(expr: &Expression<'_>) -> bool {
    matches!(
        unwrap_keep_non_null(expr),
        Expression::ConditionalExpression(_)
            | Expression::LogicalExpression(_)
            | Expression::SequenceExpression(_)
    )
}

fn linear_return_expr<'a>(body: &'a FunctionBody<'a>) -> Option<&'a Expression<'a>> {
    for stmt in &body.statements {
        match stmt {
            Statement::ReturnStatement(ret) => return ret.argument.as_ref(),
            Statement::VariableDeclaration(_)
            | Statement::FunctionDeclaration(_)
            | Statement::ExpressionStatement(_)
            | Statement::EmptyStatement(_)
            | Statement::TSTypeAliasDeclaration(_)
            | Statement::TSInterfaceDeclaration(_) => {}
            _ => return None,
        }
    }
    None
}
