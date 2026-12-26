use super::{
    conversions::Conversion, CallExpression, ContainerFacts, Expression, References, Syntax,
};
use oxc_ast::ast::{Argument, ArrayExpressionElement, ObjectPropertyKind};
use oxc_ast_visit::Visit;

use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::{ast::BindingPattern, AstKind};

pub(super) fn resolve<'a, 'ast>(
    syntax: &'a Syntax<'_, 'ast>,
    mut expr: &'a Expression<'ast>,
) -> &'a Expression<'ast> {
    let mut seen = FxHashSet::default();
    while let Expression::Identifier(id) = expr.get_inner_expression() {
        let Some(symbol) = syntax.symbol(id) else {
            break;
        };
        if !seen.insert(symbol) || syntax.semantic.scoping().symbol_is_mutated(symbol) {
            break;
        }
        let AstKind::VariableDeclarator(decl) = syntax.semantic.symbol_declaration(symbol).kind()
        else {
            break;
        };
        let (BindingPattern::BindingIdentifier(_), Some(init)) = (&decl.id, &decl.init) else {
            break;
        };
        expr = init;
    }
    expr.get_inner_expression()
}

pub(super) fn promise_input<'a, 'ast>(
    syntax: &'a Syntax<'_, 'ast>,
    call: &'a CallExpression<'ast>,
) -> Option<&'a Expression<'ast>> {
    let input = call.arguments.first()?.as_expression()?;
    // Literal arrays yield their elements directly. Keep the binding for
    // other iterables so invocation checks see the captured callback.
    Some(match resolve(syntax, input) {
        array @ Expression::ArrayExpression(_) => array,
        _ => input,
    })
}

// Promise resolution invokes a thenable even when the resulting array is unused.
// Ordinary functions in the array are values, not callbacks.
pub(in crate::test_flow) fn has_thenable<'ast>(
    syntax: &Syntax<'_, 'ast>,
    call: &CallExpression<'ast>,
) -> bool {
    let Some(input) = promise_input(syntax, call) else {
        return false;
    };
    let mut pending = vec![(input, true)];
    let mut seen = FxHashSet::default();
    while let Some((value, batch)) = pending.pop() {
        let value = resolve(syntax, value);
        if !seen.insert((value.span().start, batch)) {
            continue;
        }
        match value {
            Expression::CallExpression(inner)
                if crate::test_flow::syntax::forwards_handle_call(inner, syntax.semantic) =>
            {
                let elements = batch && inner.callee.is_specific_member_access("Array", "of");
                for arg in &inner.arguments {
                    if let Argument::SpreadElement(spread) = arg {
                        pending.push((&spread.argument, true));
                    } else if let Some(input) = arg.as_expression() {
                        pending.push((input, batch && !elements));
                    }
                }
            }
            Expression::ArrayExpression(array) if batch => {
                for item in &array.elements {
                    if let ArrayExpressionElement::SpreadElement(spread) = item {
                        pending.push((&spread.argument, true));
                    } else if let Some(item) = item.as_expression() {
                        pending.push((item, false));
                    }
                }
            }
            Expression::ObjectExpression(object) if !batch => {
                for item in &object.properties {
                    match item {
                        ObjectPropertyKind::MethodProperty(method)
                            if maybe_then(syntax, &method.key) =>
                        {
                            return true
                        }
                        ObjectPropertyKind::ObjectProperty(field)
                            if maybe_then(syntax, &field.key) && !field.value.is_literal() =>
                        {
                            return true
                        }
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            pending.push((&spread.argument, false));
                        }
                        _ => {}
                    }
                }
            }
            Expression::ConditionalExpression(choice) => {
                pending.push((&choice.consequent, batch));
                pending.push((&choice.alternate, batch));
            }
            Expression::LogicalExpression(choice) => {
                pending.push((&choice.left, batch));
                pending.push((&choice.right, batch));
            }
            _ => {}
        }
    }
    false
}

// An unresolved computed key could select the promise resolution hook.
fn maybe_then<'ast>(syntax: &Syntax<'_, 'ast>, key: &oxc_ast::ast::PropertyKey<'ast>) -> bool {
    if let Some(name) = key.static_name() {
        return name == "then";
    }
    match key.as_expression().map(|expr| resolve(syntax, expr)) {
        Some(Expression::StringLiteral(text)) => text.value == "then",
        _ => true,
    }
}

use oxc_span::GetSpan;
mod inspection;

pub(in crate::test_flow) fn formatted<'ast>(
    syntax: &Syntax<'_, 'ast>,
    call: &CallExpression<'ast>,
) -> Option<ContainerFacts> {
    let mut visitor = References {
        syntax,
        operation_depth: 0,
        await_depth: 0,
        execution: Default::default(),
        facts: ContainerFacts::default(),
    };
    visitor.format_args(call, true).then_some(visitor.facts)
}

impl<'ast> References<'_, '_, 'ast> {
    // Node consumes one argument per recognized placeholder. %% is literal.
    pub(super) fn format_args(&mut self, call: &CallExpression<'ast>, walk: bool) -> bool {
        if self.custom_inspection(call) {
            self.facts.operations.invokes_inline = true;
            self.facts.references.invokes_inline = true;
            return true;
        }
        let mut args = call.arguments.iter();
        let Some(first) = args.next().and_then(Argument::as_expression) else {
            return false;
        };
        let format = match resolve(self.syntax, first) {
            Expression::StringLiteral(text) => text.value.as_str(),
            Expression::TemplateLiteral(template) if template.expressions.is_empty() => template
                .quasis
                .first()
                .and_then(|q| q.value.cooked)
                .and_then(|s| s.as_str()),
            _ => None,
        };
        let Some(format) = format else { return false };
        let mut chars = format.chars();
        let mut found = false;
        while chars.any(|c| c == '%') {
            let kind = match chars.next() {
                Some('j') => Conversion::Json,
                Some('s' | 'd' | 'i' | 'f') => Conversion::Primitive,
                Some('o' | 'O' | 'c') => {
                    args.next();
                    continue;
                }
                _ => continue,
            };
            let Some(expr) = args.next().and_then(Argument::as_expression) else {
                break;
            };
            self.converted(expr, kind);
            if walk {
                self.visit_expression(expr);
            }
            found = true;
        }
        found
    }
}
