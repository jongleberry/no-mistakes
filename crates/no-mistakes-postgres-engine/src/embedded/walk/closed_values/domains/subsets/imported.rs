use super::{unwrap_ts_wrappers, Argument, Expression, Local, Predicate, ScopeVisitor};
use oxc_ast::ast::{
    CallExpression, FormalParameters, FunctionBody, IdentifierReference, TSType, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};

fn filter(call: &CallExpression<'_>) -> Option<(String, String)> {
    let Expression::StaticMemberExpression(m) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    let Expression::Identifier(list) = unwrap_ts_wrappers(&m.object) else {
        return None;
    };
    let [Argument::ArrowFunctionExpression(cb)] = call.arguments.as_slice() else {
        return None;
    };
    let [param] = cb.params.items.as_slice() else {
        return None;
    };
    if m.optional
        || call.optional
        || m.property.name != "filter"
        || cb.r#async
        || cb.params.rest.is_some()
        || param.initializer.is_some()
    {
        return None;
    }
    let item = param.pattern.get_binding_identifier()?;
    let Predicate::Or(left, right) = Predicate::capture(cb.get_expression()?, &item.name, 64)?
    else {
        return None;
    };
    let (
        Predicate::Not(test),
        Predicate::Same {
            variable,
            equal: true,
        },
    ) = (*left, *right)
    else {
        return None;
    };
    if *test != Predicate::Set(variable.clone()) {
        return None;
    }
    Some((list.name.to_string(), variable))
}

// Any additional use can constrain which subsets reach the query, including
// early returns, switch cases, tests on aliases, or compound conditions.
struct OtherReads<'s, 'v> {
    scope: &'s ScopeVisitor<'v>,
    names: crate::fx::FxHashSet<String>,
    filters: Vec<(String, String)>,
}

impl<'a> Visit<'a> for OtherReads<'_, '_> {
    fn visit_variable_declarator(&mut self, d: &VariableDeclarator<'a>) {
        if let Some(Expression::CallExpression(call)) = d.init.as_ref().map(unwrap_ts_wrappers) {
            if let (Some((list, selector)), super::BindingPattern::BindingIdentifier(id)) =
                (filter(call), &d.id)
            {
                self.filters.push((selector, id.name.to_string()));
                self.names.insert(list);
                self.visit_binding_pattern(&d.id);
                return;
            }
        }
        walk::walk_variable_declarator(self, d);
    }
    // Only a join directly interpolated into the executor's SQL argument
    // consumes a subset. Guard templates and callback reads still constrain it.
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let [Argument::TemplateLiteral(template), rest @ ..] = call.arguments.as_slice() else {
            return walk::walk_call_expression(self, call);
        };
        if call.optional || !self.scope.proven_executor(&call.callee) {
            return walk::walk_call_expression(self, call);
        }
        self.visit_expression(&call.callee);
        for arg in rest {
            self.visit_argument(arg);
        }
        for expr in &template.expressions {
            if let Some((_, callback, _, _)) = crate::embedded::walk::variants::mapped_join(expr) {
                self.visit_argument(callback);
            } else {
                self.visit_expression(expr);
            }
        }
    }
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        self.names.insert(id.name.to_string());
    }
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk::closed_values::domains) fn bind_selectors(
        &mut self,
        params: &FormalParameters<'_>,
        body: &FunctionBody<'_>,
    ) {
        let mut reads = None;
        for p in &params.items {
            let super::BindingPattern::BindingIdentifier(id) = &p.pattern else {
                continue;
            };
            if !p.optional
                || p.initializer.is_some()
                || !self.stable_primitives.contains(&id.span.start)
                || !matches!(
                    p.type_annotation.as_ref().map(|t| &t.type_annotation),
                    Some(TSType::TSStringKeyword(_))
                )
            {
                continue;
            }
            let other = reads.get_or_insert_with(|| {
                let mut visitor = OtherReads {
                    scope: self,
                    names: Default::default(),
                    filters: Vec::new(),
                };
                visitor.visit_function_body(body);
                // A guard on any copy can constrain all copies of that selector.
                for (selector, result) in &visitor.filters {
                    if visitor.names.contains(result) {
                        visitor.names.insert(selector.clone());
                    }
                }
                visitor.names
            });
            if !other.contains(id.name.as_str()) {
                self.note_local_value(id, Local::OptionalString(id.span.start));
            }
        }
    }

    pub(super) fn imported_subset(&self, call: &CallExpression<'_>) -> Option<Local> {
        let (list, variable) = filter(call)?;
        let Local::OptionalString(selector) = self.local_value(&variable)? else {
            return None;
        };
        Some(Local::Imported(
            *selector,
            Box::new(self.imported_list(&list)?),
        ))
    }
}
