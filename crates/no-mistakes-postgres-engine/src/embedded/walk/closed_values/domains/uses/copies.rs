//! A filtered copy of a string list, and the calls that only read it.
use super::callbacks::takes_one;
use super::{finish::Element, unwrap_ts_wrappers, Expression, Statement, Uses};
use oxc_ast::ast::{Argument, BindingIdentifier, CallExpression};
use oxc_span::GetSpan;

fn method<'e, 'a>(call: &'e CallExpression<'a>) -> Option<(&'e Expression<'a>, &'e str)> {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    Some((
        unwrap_ts_wrappers(&member.object),
        member.property.name.as_str(),
    ))
}

impl Uses {
    /// `list.filter((item) => ..)` over strings reads the list, and
    /// `copy.map(..).join(..)` reads the copy.
    pub(super) fn note_list_call(&mut self, call: &CallExpression<'_>) {
        self.note_list_arguments(call);
        match method(call) {
            Some((Expression::Identifier(list), "filter"))
                if self.strings.contains(list.name.as_str()) =>
            {
                let one_param = matches!(call.arguments.as_slice(),
                    [Argument::ArrowFunctionExpression(arrow)] if takes_one(arrow));
                if one_param {
                    self.safe.insert(list.span.start);
                }
            }
            // `map` hands its callback the array, so only a callback that
            // takes the item alone cannot write the copy.
            Some((Expression::CallExpression(map), "join")) => {
                if let Some((Expression::Identifier(copy), "map")) = method(map) {
                    match map.arguments.as_slice() {
                        [Argument::ArrowFunctionExpression(arrow)] if takes_one(arrow) => {
                            self.field_reads.insert(copy.span.start);
                        }
                        [Argument::Identifier(callback)] => self.callbacks.calls.push((
                            copy.name.to_string(),
                            copy.span.start,
                            callback.name.to_string(),
                        )),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn note_copy(
        &mut self,
        init: Option<&Expression<'_>>,
        id: &BindingIdentifier<'_>,
        stmts: &[Statement<'_>],
    ) {
        let Some(Expression::CallExpression(call)) = init.map(unwrap_ts_wrappers) else {
            return;
        };
        if matches!(method(call), Some((Expression::Identifier(_), "filter"))) {
            self.copies.push((
                id.name.to_string(),
                id.span.start,
                stmts[0].span().start,
                stmts[stmts.len() - 1].span().end,
            ));
        }
    }
}

impl Uses {
    /// A guarded `const row = tuple[position]` reads the tuple. The row must
    /// then be read like a found row, so it is checked as one.
    pub(super) fn note_indexed_row(
        &mut self,
        statement: &Statement<'_>,
        check: u32,
        stmts: &[Statement<'_>],
    ) {
        let Statement::VariableDeclaration(declaration) = statement else {
            return;
        };
        let [item] = declaration.declarations.as_slice() else {
            return;
        };
        let (Some(row), Some(Expression::ComputedMemberExpression(member))) = (
            item.id.get_identifier_name(),
            item.init.as_ref().map(unwrap_ts_wrappers),
        ) else {
            return;
        };
        let (Expression::Identifier(tuple), Expression::Identifier(_)) =
            (&member.object, &member.expression)
        else {
            return;
        };
        self.safe.insert(tuple.span.start);
        self.field_reads.insert(check);
        if !self.strings.contains(tuple.name.as_str()) {
            self.elements.push(Element {
                name: row.to_string(),
                start: stmts[0].span().start,
                end: stmts[stmts.len() - 1].span().end,
                array: tuple.name.to_string(),
                field: None,
            });
        }
    }
}
