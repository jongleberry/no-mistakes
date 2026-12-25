use super::CallbackParamFinder;
use oxc_ast::ast::{ArrayExpressionElement, CallExpression, Expression, ObjectPropertyKind};

fn is_page_producer(method: &str) -> bool {
    matches!(
        method,
        "newPage"
            | "newContext"
            | "waitForEvent"
            | "pages"
            | "contexts"
            | "opener"
            | "page"
            | "context"
            | "mainFrame"
            | "frame"
            | "frames"
    )
}

impl CallbackParamFinder<'_, '_> {
    pub(super) fn expr_tracks_handle(&self, expr: &Expression<'_>) -> bool {
        let mut current = expr.get_inner_expression();
        while let Expression::AwaitExpression(awaited) = current {
            current = awaited.argument.get_inner_expression();
        }
        match current {
            Expression::Identifier(id) => self.ident_tracked(id),
            Expression::StaticMemberExpression(member) => self.expr_tracks_handle(&member.object),
            Expression::ComputedMemberExpression(member) => self.expr_tracks_handle(&member.object),
            Expression::CallExpression(call) => self.call_tracks_handle(call),
            other => self.nested_tracks_handle(other),
        }
    }

    fn ident_tracked(&self, id: &oxc_ast::ast::IdentifierReference<'_>) -> bool {
        id.reference_id
            .get()
            .and_then(|ref_id| self.semantic.scoping().get_reference(ref_id).symbol_id())
            .is_some_and(|sym| self.tracked.contains(&sym))
    }

    fn call_tracks_handle(&self, call: &CallExpression<'_>) -> bool {
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return false;
        };
        is_page_producer(member.property.name.as_str()) && self.expr_tracks_handle(&member.object)
    }

    fn nested_tracks_handle(&self, expr: &Expression<'_>) -> bool {
        match expr {
            Expression::ArrayExpression(array) => self.array_tracks_handle(&array.elements),
            Expression::ObjectExpression(object) => self.object_tracks_handle(&object.properties),
            Expression::ConditionalExpression(choice) => [&choice.consequent, &choice.alternate]
                .into_iter()
                .any(|branch| self.expr_tracks_handle(branch)),
            Expression::LogicalExpression(logical) => [&logical.left, &logical.right]
                .into_iter()
                .any(|side| self.expr_tracks_handle(side)),
            _ => false,
        }
    }

    fn array_tracks_handle(&self, elements: &[ArrayExpressionElement<'_>]) -> bool {
        elements.iter().any(|el| match el {
            ArrayExpressionElement::SpreadElement(spread) => {
                self.expr_tracks_handle(&spread.argument)
            }
            _ => el
                .as_expression()
                .is_some_and(|inner| self.expr_tracks_handle(inner)),
        })
    }

    fn object_tracks_handle(&self, properties: &[ObjectPropertyKind<'_>]) -> bool {
        properties.iter().any(|prop| match prop {
            ObjectPropertyKind::ObjectProperty(prop) => self.expr_tracks_handle(&prop.value),
            ObjectPropertyKind::SpreadProperty(prop) => self.expr_tracks_handle(&prop.argument),
            ObjectPropertyKind::MethodProperty(_) => false,
        })
    }
}
