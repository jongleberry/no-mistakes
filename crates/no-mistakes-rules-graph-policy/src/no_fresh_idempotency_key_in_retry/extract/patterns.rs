//! Map binding patterns to argument positions and literal object/array paths.
use super::super::facts::{ExprFact, FnId, LocalBinding, Parameter, SymId};
use super::body::ExtractCtx;
use super::callee::unwrap_expr;
use oxc_ast::ast::{
    BindingPattern, Expression, FormalParameter, ObjectPropertyKind, VariableDeclarator,
};

impl ExtractCtx<'_, '_> {
    pub(super) fn record_parameter(&mut self, id: FnId, index: usize, param: &FormalParameter<'_>) {
        if let BindingPattern::BindingIdentifier(ident) = &param.pattern {
            self.record_receiver(
                ident.symbol_id().index() as SymId,
                param.type_annotation.as_deref(),
                None,
            );
        }
        let bindings = self.pattern(id, index, &param.pattern, param.initializer.as_deref());
        self.facts.functions[id].params.extend(bindings);
    }

    pub(super) fn record_pattern(
        &mut self,
        id: FnId,
        decl: &VariableDeclarator<'_>,
        init: &Expression<'_>,
    ) {
        let value = self.expr_fact(id, init);
        for binding in self.pattern(id, 0, &decl.id, None) {
            let sources = binding.project(&value);
            let expr = match sources.as_slice() {
                [(source, _)] => (*source).clone(),
                _ => ExprFact::Conditional(sources.into_iter().map(|(v, _)| v.clone()).collect()),
            };
            self.facts.functions[id].locals.insert(
                binding.symbol,
                LocalBinding::Expr {
                    expr,
                    offset: decl.span.end,
                },
            );
        }
    }

    fn pattern(
        &mut self,
        id: FnId,
        index: usize,
        pattern: &BindingPattern<'_>,
        initial: Option<&Expression<'_>>,
    ) -> Vec<Parameter> {
        let mut bindings = Vec::new();
        let mut work = vec![(pattern, Vec::new(), Vec::new(), initial)];
        while let Some((pattern, path, mut defaults, initial)) = work.pop() {
            if let Some(expr) = initial {
                if matches!(pattern, BindingPattern::ObjectPattern(_)) {
                    if let Expression::ObjectExpression(obj) = unwrap_expr(expr) {
                        self.binding_objects.insert(obj.span.start);
                    }
                }
                defaults.push((path.len(), self.expr_fact(id, expr)));
            }
            match pattern {
                BindingPattern::BindingIdentifier(ident) => bindings.push(Parameter {
                    index,
                    symbol: ident.symbol_id().index() as SymId,
                    path,
                    defaults,
                }),
                BindingPattern::AssignmentPattern(pair) => {
                    work.push((&pair.left, path, defaults, Some(&pair.right)));
                }
                BindingPattern::ObjectPattern(obj) => {
                    for prop in obj.properties.iter().rev() {
                        let mut next = path.clone();
                        next.push(
                            prop.key
                                .static_name()
                                .and_then(|s| s.as_str().map(str::to_owned)),
                        );
                        work.push((&prop.value, next, defaults.clone(), None));
                    }
                }
                BindingPattern::ArrayPattern(arr) => {
                    for (idx, elem) in arr.elements.iter().enumerate().rev() {
                        if let Some(inner) = elem.as_binding_pattern() {
                            let mut next = path.clone();
                            next.push(Some(idx.to_string()));
                            work.push((inner, next, defaults.clone(), None));
                        }
                    }
                }
            }
        }
        bindings
    }

    pub(super) fn container_fact(&mut self, id: FnId, expr: &Expression<'_>) -> ExprFact {
        let mut props = Vec::new();
        match unwrap_expr(expr) {
            Expression::ObjectExpression(obj) => {
                for prop in &obj.properties {
                    let ObjectPropertyKind::ObjectProperty(pair) = prop else {
                        return ExprFact::Unknown;
                    };
                    let Some(key) = pair
                        .key
                        .static_name()
                        .and_then(|s| s.as_str().map(str::to_owned))
                    else {
                        return ExprFact::Unknown;
                    };
                    props.push((key, self.expr_fact(id, &pair.value)));
                }
            }
            Expression::ArrayExpression(arr) => {
                for (idx, elem) in arr.elements.iter().enumerate() {
                    let Some(value) = elem.as_expression() else {
                        return ExprFact::Unknown;
                    };
                    props.push((idx.to_string(), self.expr_fact(id, value)));
                }
            }
            _ => return ExprFact::Unknown,
        }
        ExprFact::Object(props)
    }
}
