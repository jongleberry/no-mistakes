impl Collector<'_> {
    fn lower_factory_body(
        &self,
        expr: Option<&Expression<'_>>,
        block: Option<&FunctionBody<'_>>,
    ) -> (Option<ClientIr>, Vec<ClientIr>) {
        if let Some(e) = expr {
            let lowered = lower_expr(e, self.imports, self.bindings, &self.types);
            let linear_ret = (!is_branching_expr(e)).then(|| lowered.clone());
            (linear_ret, vec![lowered])
        } else if let Some(b) = block {
            let return_exprs = collect_fn_return_exprs(b, self.imports, self.bindings, &self.types);
            let linear_ret = linear_return_expr(b)
                .filter(|e| !is_branching_expr(e))
                .map(|e| lower_expr(e, self.imports, self.bindings, &self.types));
            (linear_ret, return_exprs)
        } else {
            (None, Vec::new())
        }
    }

    fn lower_map_init(
        &self,
        new: &oxc_ast::ast::NewExpression<'_>,
    ) -> (bool, Vec<ClientIr>, Vec<EntriesIr>, TypeHint) {
        let mut init_ok = new.arguments.len() <= 1
            && !matches!(new.arguments.first(), Some(Argument::SpreadElement(_)));
        let mut init_values = Vec::new();
        let mut init_sources = Vec::new();
        let type_hint = new
            .type_arguments
            .as_ref()
            .and_then(|args| args.params.get(1))
            .map_or_else(TypeHint::default, |val| self.types.is_client_hint(val));
        if let Some(arg) = new.arguments.first().and_then(Argument::as_expression) {
            let cast_hint = self.types.expr_cast_entries_hint(arg);
            if !cast_hint.is_empty() {
                init_sources.push(EntriesIr::TypeHint(cast_hint));
            }
            match unwrap_keep_non_null(arg) {
                Expression::NullLiteral(_) => {}
                e if is_global_undefined(e, self.bindings) => {}
                Expression::ArrayExpression(arr) => {
                    for el in &arr.elements {
                        if let ArrayExpressionElement::SpreadElement(sp) = el {
                            init_ok = false;
                            init_sources.extend(lower_entries_source(
                                &sp.argument,
                                self.imports,
                                self.bindings,
                                &self.types,
                            ));
                            continue;
                        }
                        let Some(val) = map_entry_value(el) else {
                            init_ok = false;
                            if let Some(e) = el.as_expression() {
                                init_sources.extend(lower_entries_source(
                                    e,
                                    self.imports,
                                    self.bindings,
                                    &self.types,
                                ));
                            }
                            continue;
                        };
                        init_values.push(lower_expr(val, self.imports, self.bindings, &self.types));
                    }
                }
                other => {
                    init_ok = false;
                    init_sources.extend(lower_entries_source(
                        other,
                        self.imports,
                        self.bindings,
                        &self.types,
                    ));
                }
            }
        }
        (init_ok, init_values, init_sources, type_hint)
    }

    fn lower_object_props(&self, obj: Option<&ObjectExpression<'_>>) -> Vec<ObjInitProp> {
        let Some(obj) = obj else { return Vec::new() };
        obj.properties
            .iter()
            .map(|prop| match prop {
                ObjectPropertyKind::SpreadProperty(sp) => ObjInitProp::Spread(lower_expr(
                    &sp.argument,
                    self.imports,
                    self.bindings,
                    &self.types,
                )),
                ObjectPropertyKind::MethodProperty(m) => {
                    let this_safe = !fn_writes_or_escapes_this(m.value.body.as_deref());
                    match m.kind {
                        ObjectMethodKind::Get => ObjInitProp::Getter {
                            key: prop_key_name(&m.key),
                            returns: m.value.body.as_deref().map_or_else(Vec::new, |b| {
                                collect_fn_return_exprs(b, self.imports, self.bindings, &self.types)
                            }),
                            this_safe,
                        },
                        ObjectMethodKind::Set => ObjInitProp::Setter { this_safe },
                        ObjectMethodKind::Method => ObjInitProp::Method {
                            key: prop_key_name(&m.key),
                            this_safe,
                        },
                    }
                }
                ObjectPropertyKind::ObjectProperty(p) => {
                    let this_safe_method = match unwrap_keep_non_null(&p.value) {
                        Expression::ArrowFunctionExpression(_) => true,
                        Expression::FunctionExpression(f) => {
                            !fn_writes_or_escapes_this(f.body.as_deref())
                        }
                        _ => false,
                    };
                    ObjInitProp::Data {
                        key: prop_key_name(&p.key),
                        value: lower_expr(&p.value, self.imports, self.bindings, &self.types),
                        this_safe_method,
                    }
                }
            })
            .collect()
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
    pair_value_expr(el.as_expression()?)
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
