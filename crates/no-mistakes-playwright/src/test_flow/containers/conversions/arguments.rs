use super::{forwards_handle_call, Argument, CallExpression, Conversion, Expression, References};

// Argument expressions always run. Only consumed values undergo conversion.
fn consumed(callee: &Expression<'_>) -> usize {
    if callee.is_specific_id("parseInt") {
        return 2;
    }
    let Expression::StaticMemberExpression(member) = callee.get_inner_expression() else {
        return 1;
    };
    let Expression::Identifier(owner) = member.object.get_inner_expression() else {
        return usize::MAX;
    };
    match (owner.name.as_str(), member.property.name.as_str()) {
        ("Date", "now") | ("Math", "random") => 0,
        ("Date", "UTC") => 7,
        ("Math", "max" | "min" | "hypot") | ("String", _) | ("Object", "assign") => usize::MAX,
        ("Math", "atan2" | "imul" | "pow") | ("Number", "parseInt") | ("URL", _) => 2,
        _ => 1,
    }
}

impl<'ast> References<'_, '_, 'ast> {
    pub(in crate::test_flow::containers) fn record_conversion(
        &mut self,
        call: &CallExpression<'ast>,
    ) {
        let callee = &call.callee;
        if callee.is_specific_member_access("Object", "getOwnPropertyDescriptor")
            || callee.is_specific_member_access("Object", "hasOwn")
        {
            if let Some(key) = call.arguments.get(1).and_then(Argument::as_expression) {
                self.converted(key, Conversion::StringHint);
            }
            return;
        }
        if callee.is_specific_member_access("Array", "from") {
            if let Some(input) = call.arguments.first().and_then(Argument::as_expression) {
                self.consume_array_input(input);
            }
            return;
        }
        if let Some(first) = call.arguments.first().and_then(Argument::as_expression) {
            if callee.is_specific_member_access("String", "raw") {
                self.raw_template(first);
            }
            if callee.is_specific_member_access("Object", "fromEntries") {
                self.iterate(first);
                self.entry_keys(first);
            } else if callee.is_specific_member_access("Object", "assign")
                && call.arguments.len() > 1
            {
                self.assign_keys(first, &call.arguments[1..]);
            }
        }
        let Some(kind) = self.argument_conversion(call) else {
            return;
        };
        let skip = usize::from(callee.is_specific_member_access("Object", "assign"));
        for arg in call.arguments.iter().skip(skip).take(consumed(callee)) {
            if let Argument::SpreadElement(spread) = arg {
                self.converted(&spread.argument, kind);
            } else if let Some(value) = arg.as_expression() {
                self.converted(value, kind);
            }
        }
    }

    fn argument_conversion(&self, call: &CallExpression<'ast>) -> Option<Conversion> {
        let callee = &call.callee;
        Some(if callee.is_specific_member_access("JSON", "stringify") {
            Conversion::Json
        } else if callee.is_specific_id("String") {
            Conversion::StringHint
        } else if callee.is_specific_id("structuredClone") {
            Conversion::DeepRead
        } else if callee.is_specific_member_access("Object", "assign") {
            Conversion::Copy
        } else if ["values", "entries", "fromEntries"]
            .iter()
            .any(|name| callee.is_specific_member_access("Object", name))
        {
            Conversion::Read
        } else if crate::test_flow::syntax::inert_predicate(callee)
            || forwards_handle_call(call, self.syntax.semantic)
        {
            return None;
        } else {
            Conversion::Primitive
        })
    }
}
