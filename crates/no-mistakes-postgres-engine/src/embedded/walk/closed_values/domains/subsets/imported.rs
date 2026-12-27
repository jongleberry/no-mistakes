use super::{unwrap_ts_wrappers, Argument, Expression, Local, Predicate, ScopeVisitor};
impl ScopeVisitor<'_> {
    pub(super) fn imported_subset(&self, call: &oxc_ast::ast::CallExpression<'_>) -> Option<Local> {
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
        let Local::OptionalString(selector) = self.local_value(&variable)? else {
            return None;
        };
        Some(Local::Imported(
            *selector,
            Box::new(self.imported_list(&list.name)?),
        ))
    }
}
