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
#[derive(Default)]
struct OtherReads {
    names: crate::fx::FxHashSet<String>,
    filters: Vec<(String, String)>,
}

impl<'a> Visit<'a> for OtherReads {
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
    // Only the receiver in a joined interpolation is consumed by the
    // expansion. Reads in the callback still count as other uses.
    fn visit_template_literal(&mut self, template: &oxc_ast::ast::TemplateLiteral<'a>) {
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
                let mut visitor = OtherReads::default();
                visitor.visit_function_body(body);
                // A guard on any copy can constrain all copies of that selector.
                for (selector, result) in &visitor.filters {
                    if visitor.names.contains(result) {
                        visitor.names.insert(selector.clone());
                    }
                }
                visitor
            });
            if !other.names.contains(id.name.as_str()) {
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
