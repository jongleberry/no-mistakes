//! Map binding patterns to argument positions and literal object/array paths.
use super::super::facts::{ExprFact, FnId, LocalBinding, Parameter, SymId};
use super::body::ExtractCtx;
use super::callee::unwrap_expr;
use oxc_ast::ast::{
    BindingPattern, Expression, FormalParameter, ObjectPropertyKind, VariableDeclarator,
};

impl ExtractCtx<'_, '_> {
    pub(super) fn record_parameter(&mut self, id: FnId, index: usize, param: &FormalParameter<'_>) {
        let initial = param.initializer.as_ref().map(|e| self.expr_fact(id, e));
        if let BindingPattern::BindingIdentifier(ident) = &param.pattern {
            self.record_receiver(
                ident.symbol_id().index() as SymId,
                param.type_annotation.as_deref(),
                None,
            );
        }
        for mut binding in self.pattern(id, index, &param.pattern) {
            if binding.path.is_empty() {
                binding.default = initial.clone();
            } else {
                binding.container_default = initial.clone();
            }
            self.facts.functions[id].params.push(binding);
        }
    }

    pub(super) fn record_pattern(
        &mut self,
        id: FnId,
        decl: &VariableDeclarator<'_>,
        init: &Expression<'_>,
    ) {
        let value = self.expr_fact(id, init);
        for binding in self.pattern(id, 0, &decl.id) {
            let mut expr = value
                .project(&binding.path)
                .cloned()
                .unwrap_or(ExprFact::Unknown);
            if let Some(default) = binding.default {
                expr = match expr {
                    ExprFact::Undefined => default,
                    ExprFact::Unknown => ExprFact::Conditional(vec![expr, default]),
                    _ => expr,
                };
            }
            self.facts.functions[id].locals.insert(
                binding.symbol,
                LocalBinding::Expr {
                    expr,
                    offset: decl.span.end,
                },
            );
        }
    }

    fn pattern(&mut self, id: FnId, index: usize, pattern: &BindingPattern<'_>) -> Vec<Parameter> {
        let mut bindings = Vec::new();
        let mut work = vec![(pattern, Vec::new(), None)];
        while let Some((pattern, path, default)) = work.pop() {
            match pattern {
                BindingPattern::BindingIdentifier(ident) => bindings.push(Parameter {
                    index,
                    symbol: ident.symbol_id().index() as SymId,
                    path,
                    default,
                    container_default: None,
                }),
                BindingPattern::AssignmentPattern(pair) => {
                    work.push((&pair.left, path, Some(self.expr_fact(id, &pair.right))));
                }
                BindingPattern::ObjectPattern(obj) => {
                    for prop in obj.properties.iter().rev() {
                        let mut next = path.clone();
                        next.push(
                            prop.key
                                .static_name()
                                .and_then(|s| s.as_str().map(str::to_owned))
                                .unwrap_or_default(),
                        );
                        work.push((&prop.value, next, None));
                    }
                }
                BindingPattern::ArrayPattern(arr) => {
                    for (idx, elem) in arr.elements.iter().enumerate().rev() {
                        if let Some(inner) = elem.as_binding_pattern() {
                            let mut next = path.clone();
                            next.push(idx.to_string());
                            work.push((inner, next, None));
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

impl ExprFact {
    pub(in super::super) fn project(&self, path: &[String]) -> Option<&Self> {
        let mut current = self;
        for key in path {
            let Self::Object(props) = current else {
                return None;
            };
            current = props
                .iter()
                .rev()
                .find(|(name, _)| name == key)
                .map_or(&Self::Undefined, |(_, value)| value);
        }
        Some(current)
    }
}
