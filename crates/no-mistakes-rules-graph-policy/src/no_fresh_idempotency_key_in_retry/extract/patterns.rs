//! Map binding patterns to argument positions and literal object/array paths.
use super::super::facts::{
    DefaultSite, ExprFact, FnId, LocalBinding, Parameter, Projection, SymId,
};
use super::body::ExtractCtx;
use super::callee::unwrap_expr;
use oxc_ast::ast::{
    ArrayExpressionElement, BindingPattern, Expression, FormalParameter, ObjectMethodKind,
    ObjectPropertyKind, VariableDeclarator,
};
use oxc_span::GetSpan;

impl ExtractCtx<'_, '_> {
    pub(super) fn record_parameter(&mut self, id: FnId, index: usize, param: &FormalParameter<'_>) {
        if let BindingPattern::BindingIdentifier(ident) = &param.pattern {
            self.record_receiver(
                ident.symbol_id().index() as SymId,
                param.type_annotation.as_deref(),
                None,
            );
        }
        let bindings = self.pattern(
            id,
            index,
            &param.pattern,
            param.initializer.as_deref(),
            None,
        );
        self.facts.functions[id].params.extend(bindings);
    }

    pub(super) fn record_pattern(
        &mut self,
        id: FnId,
        decl: &VariableDeclarator<'_>,
        init: &Expression<'_>,
    ) {
        let value = self.expr_fact(id, init);
        for binding in self.pattern(id, 0, &decl.id, None, Some(&value)) {
            let sources = binding.projection.project(&value);
            let projected = |source| binding.value(source).into_owned();
            let expr = match sources.as_slice() {
                [(source, _)] => projected(source),
                _ => {
                    ExprFact::Conditional(sources.into_iter().map(|(v, _)| projected(v)).collect())
                }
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
        local: Option<&ExprFact>,
    ) -> Vec<Parameter> {
        let mut bindings = Vec::new();
        let mut work = vec![(pattern, Vec::new(), Vec::new(), initial)];
        while let Some((pattern, path, mut defaults, initial)) = work.pop() {
            if let Some(expr) = initial {
                // The prefix selects this initializer before projecting its children.
                self.facts.functions[id].defaults.push(DefaultSite {
                    range: expr.span().start..expr.span().end,
                    index,
                    local: local.cloned(),
                    projection: Projection {
                        path: path.clone(),
                        defaults: defaults.clone(),
                    },
                });
                defaults.push((path.len(), self.expr_fact(id, expr)));
            }
            match pattern {
                BindingPattern::BindingIdentifier(ident) => bindings.push(Parameter {
                    index,
                    symbol: ident.symbol_id().index() as SymId,
                    projection: Projection { path, defaults },
                    rest_exclusions: None,
                }),
                BindingPattern::AssignmentPattern(pair) => {
                    work.push((&pair.left, path, defaults, Some(&pair.right)));
                }
                BindingPattern::ObjectPattern(obj) => {
                    let rest = obj
                        .rest
                        .as_ref()
                        .and_then(|r| r.argument.get_binding_identifier());
                    let mut excluded = no_mistakes_core::fx::FxHashSet::default();
                    for prop in obj.properties.iter().rev() {
                        let key = prop
                            .key
                            .static_name()
                            .and_then(|s| s.as_str().map(str::to_owned));
                        if rest.is_some() {
                            excluded.extend(key.iter().cloned());
                        }
                        let mut next = path.clone();
                        next.push(key);
                        work.push((&prop.value, next, defaults.clone(), None));
                    }
                    if let Some(ident) = rest {
                        bindings.push(Parameter {
                            index,
                            symbol: ident.symbol_id().index() as SymId,
                            projection: Projection { path, defaults },
                            rest_exclusions: Some(excluded),
                        });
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
        let mut opaque = false;
        match unwrap_expr(expr) {
            Expression::ObjectExpression(obj) => {
                for prop in &obj.properties {
                    let (key, value) = match prop {
                        ObjectPropertyKind::ObjectProperty(pair) => {
                            (&pair.key, self.expr_fact(id, &pair.value))
                        }
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            opaque = true;
                            props.push((String::new(), self.expr_fact(id, &spread.argument)));
                            continue;
                        }
                        ObjectPropertyKind::MethodProperty(method) => {
                            opaque |= method.kind != ObjectMethodKind::Method;
                            (
                                &method.key,
                                ExprFact::FnRef(self.extract_fn_expr(id, &method.value, None)),
                            )
                        }
                    };
                    let name = key
                        .static_name()
                        .and_then(|s| s.as_str().map(str::to_owned));
                    opaque |= name.is_none();
                    props.push((name.unwrap_or_default(), value));
                }
            }
            Expression::ArrayExpression(arr) => {
                for (idx, elem) in arr.elements.iter().enumerate() {
                    let value = match elem {
                        ArrayExpressionElement::SpreadElement(spread) => {
                            opaque = true;
                            self.expr_fact(id, &spread.argument)
                        }
                        _ => elem
                            .as_expression()
                            .map_or(ExprFact::Undefined, |value| self.expr_fact(id, value)),
                    };
                    props.push((idx.to_string(), value));
                }
            }
            _ => return ExprFact::Unknown,
        }
        if opaque {
            ExprFact::OpaqueContainer(Box::new(ExprFact::Opaque(
                props.into_iter().map(|(_, value)| value).collect(),
            )))
        } else {
            ExprFact::Object(props)
        }
    }
}
