//! A caller walk discards transformations, so prove every suffix before following it.
use super::{PathOrigin, Projector};
use oxc_ast::ast::{CallExpression, Expression};

impl<'a> Projector<'a, '_> {
    pub(in super::super) fn forwarded_glob(
        &mut self,
        expression: &Expression<'a>,
        depth: usize,
    ) -> bool {
        if depth >= 16 {
            return false;
        }
        let call = match expression.get_inner_expression() {
            Expression::Identifier(id) => {
                return self
                    .const_init(id)
                    .is_some_and(|init| self.forwarded_glob(init, depth + 1));
            }
            Expression::CallExpression(call) => call,
            _ => return false,
        };
        // The exact path projection already checked the native binding. A later
        // absolute component of resolve could discard the caller's base.
        if !self.native_join_call(call, true) {
            return false;
        }
        let mut parts = call.arguments.iter();
        parts
            .next()
            .and_then(|part| part.as_expression())
            .is_some_and(|part| self.forwarded_parameter(part, depth + 1))
            && parts.all(|part| {
                part.as_expression()
                    .and_then(|value| self.path_text(value, depth + 1))
                    .is_some_and(|text| {
                        !text.starts_with('/')
                            && !text.contains(':')
                            && PathOrigin::is_simple_glob(&text)
                    })
            })
    }

    pub(in super::super) fn native_join_call(
        &self,
        call: &CallExpression<'_>,
        resolve: bool,
    ) -> bool {
        let name = match call.callee.get_inner_expression() {
            Expression::Identifier(id) => id.name.as_str(),
            Expression::StaticMemberExpression(member) => member.property.name.as_str(),
            _ => return false,
        };
        name == "join" || (resolve && name == "resolve")
    }

    pub(in super::super) fn literal_join(
        &mut self,
        call: &CallExpression<'a>,
        forwarded: bool,
        require_tail: bool,
        literal: impl Fn(&str) -> bool,
    ) -> bool {
        if !self.native_join_call(call, false) || require_tail && call.arguments.len() < 2 {
            return false;
        }
        let mut parts = call.arguments.iter();
        if forwarded
            && !parts
                .next()
                .and_then(|part| part.as_expression())
                .is_some_and(|part| self.forwarded_parameter(part, 0))
        {
            return false;
        }
        parts.all(|part| {
            let Some(Expression::StringLiteral(text)) = part.as_expression() else {
                return false;
            };
            literal(&crate::ast::js_literal(text))
        })
    }

    pub(in super::super) fn forwarded_parameter(
        &mut self,
        expression: &Expression<'a>,
        depth: usize,
    ) -> bool {
        if depth >= 16 {
            return false;
        }
        let Expression::Identifier(id) = expression.get_inner_expression() else {
            return false;
        };
        self.param_origin(id).is_some()
            || self
                .const_init(id)
                .is_some_and(|init| self.forwarded_parameter(init, depth + 1))
    }
}
