use super::{Event, ImportRef, LowerError, Syntax, Value};
use crate::test_flow::BindingTarget;
use oxc_ast::ast::{ChainElement, Expression, VariableDeclarator};
use oxc_syntax::operator::LogicalOperator;

// Distinguish an unsupported import from an unrelated expression. The
// former must survive lowering so a called helper can report the reason.
fn awaited_import(expr: &Expression<'_>) -> Option<Option<String>> {
    let Expression::AwaitExpression(wait) = expr.get_inner_expression() else {
        return None;
    };
    let Expression::ImportExpression(load) = wait.argument.get_inner_expression() else {
        return None;
    };
    Some(match load.source.get_inner_expression() {
        Expression::StringLiteral(text) if load.options.is_none() && load.phase.is_none() => {
            text.value.as_str().map(str::to_owned)
        }
        _ => None,
    })
}

impl Syntax<'_, '_> {
    pub(super) fn declaration(
        &self,
        item: &VariableDeclarator<'_>,
        output: &mut Vec<Event>,
    ) -> Result<(), LowerError> {
        let line = self.line(item.span.start);
        let target = self.binding_target(&item.id, line)?;
        let init = item.init.as_ref().ok_or(LowerError {
            line,
            reason: "could not lower a variable declaration without an initializer",
        })?;
        if let (BindingTarget::Object(fields), Some(spec)) = (&target, awaited_import(init)) {
            if fields.is_empty() {
                return Err(self.lower_err_for_expr(init));
            }
            for (key, id) in fields {
                let value = Value::Dynamic(spec.as_ref().map(|s| ImportRef::new(s, key)));
                output.push(Event::Bind(BindingTarget::Name(*id), line, value));
            }
        } else {
            output.push(Event::Bind(target, line, self.value(init)?));
        }
        Ok(())
    }

    pub(super) fn member_value(
        &self,
        object: &Expression<'_>,
        name: &str,
    ) -> Result<Value, LowerError> {
        if let Some(spec) = awaited_import(object) {
            return Ok(Value::Dynamic(spec.map(|s| ImportRef::new(&s, name))));
        }
        Ok(Value::Member(Box::new(self.value(object)?), name.into()))
    }

    pub(super) fn fallback(&self, expr: &Expression<'_>) -> Option<Value> {
        let Expression::LogicalExpression(choice) = expr else {
            return None;
        };
        if choice.operator != LogicalOperator::Coalesce {
            return None;
        }
        let owner = match choice.left.get_inner_expression() {
            Expression::Identifier(id) => id,
            Expression::ChainExpression(chain) => {
                let ChainElement::StaticMemberExpression(member) = &chain.expression else {
                    return None;
                };
                let Expression::Identifier(id) = member.object.get_inner_expression() else {
                    return None;
                };
                id
            }
            _ => return None,
        };
        let right = self.value(&choice.right).ok()?;
        matches!(right, Value::Dynamic(_) | Value::Import(_))
            .then_some(Value::Fallback(self.symbol(owner)?, Box::new(right)))
    }
}

impl Syntax<'_, '_> {
    // Only the single read can see this response. Aliasing it could replace
    // status with arbitrary code before the optional call.
    pub(super) fn navigation_status(
        &self,
        chain: &oxc_ast::ast::ChainExpression<'_>,
    ) -> Option<Value> {
        let ChainElement::CallExpression(call) = &chain.expression else {
            return None;
        };
        let Expression::StaticMemberExpression(access) = &call.callee else {
            return None;
        };
        if call.optional
            || !call.arguments.is_empty()
            || !access.optional
            || access.property.name != "status"
        {
            return None;
        }
        let Expression::Identifier(id) = &access.object else {
            return None;
        };
        let reply = self.symbol(id)?;
        let oxc_ast::AstKind::VariableDeclarator(decl) =
            self.semantic.symbol_declaration(reply).kind()
        else {
            return None;
        };
        if !matches!(decl.id, oxc_ast::ast::BindingPattern::BindingIdentifier(_))
            || self.semantic.symbol_references(reply).count() != 1
        {
            return None;
        }
        let Expression::AwaitExpression(wait) = decl.init.as_ref()?.get_inner_expression() else {
            return None;
        };
        let Expression::CallExpression(nav) = wait.argument.get_inner_expression() else {
            return None;
        };
        let Expression::StaticMemberExpression(method) = &nav.callee else {
            return None;
        };
        if nav.optional
            || method.optional
            || !matches!(method.property.name.as_str(), "goto" | "reload")
        {
            return None;
        }
        let Expression::Identifier(page) = &method.object else {
            return None;
        };
        Some(Value::NavigationStatus(self.symbol(page)?, reply))
    }
}
