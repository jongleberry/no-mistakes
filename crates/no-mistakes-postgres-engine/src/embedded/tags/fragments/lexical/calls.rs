//! A call can expose more than a bare identifier to mutation. Keep the
//! execution context of each projection until aliases have been resolved.
use super::{FragmentBindings, Key, Read};
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, ArrayExpressionElement, Expression, ObjectPropertyKind};
use oxc_ast::AstKind;
use oxc_span::{GetSpan, Span};

#[derive(Clone, Copy, Default)]
struct Context {
    function: Option<Span>,
    loop_end: u32,
}

pub(super) struct ReadOrder {
    pub(super) function: Option<Span>,
    pub(super) limit: u32,
    pub(super) enclosing: u32,
}

#[derive(Default)]
pub(in crate::embedded::tags::fragments) struct Calls {
    stack: Vec<Context>,
    boundaries: std::collections::BTreeMap<u32, Context>,
    pub(super) arguments: Vec<(Key, Option<Span>, u32)>,
    enclosing: FxHashMap<u32, u32>,
}

impl Calls {
    fn current(&self) -> Context {
        self.stack.last().copied().unwrap_or_default()
    }

    pub(super) fn order(&self, position: u32, result: u32) -> ReadOrder {
        let context = self
            .boundaries
            .range(..=position)
            .next_back()
            .map(|(_, context)| *context)
            .unwrap_or_default();
        // A closure can run twice on a captured row. A row created by the
        // function itself is fresh on each invocation.
        let mut limit = position.max(context.loop_end);
        if let Some(body) = context.function {
            if result < body.start || result >= body.end {
                limit = body.end;
            }
        }
        ReadOrder {
            function: context.function,
            limit,
            enclosing: self.enclosing.get(&position).copied().unwrap_or_default(),
        }
    }

    pub(in crate::embedded::tags::fragments) fn leave(&mut self, kind: AstKind<'_>) {
        if kind.is_iteration_statement() || is_function(kind) {
            self.stack.pop();
            self.boundaries.insert(kind.span().end, self.current());
        }
    }
}

impl FragmentBindings {
    pub(in crate::embedded::tags::fragments) fn enter(&mut self, kind: AstKind<'_>) {
        if kind.is_iteration_statement() || is_function(kind) {
            let span = kind.span();
            let mut context = self.calls.current();
            if is_function(kind) {
                context = Context {
                    function: Some(span),
                    loop_end: 0,
                };
            } else {
                context.loop_end = context.loop_end.max(span.end);
            }
            self.calls.stack.push(context);
            self.calls.boundaries.insert(span.start, context);
        }
        let (args, end) = match kind {
            AstKind::CallExpression(call) => {
                if let Some(member) = unwrap_ts_wrappers(&call.callee).as_member_expression() {
                    self.expose(member.object(), call.span.end);
                }
                (&call.arguments, call.span.end)
            }
            AstKind::NewExpression(new) => (&new.arguments, new.span.end),
            _ => return,
        };
        for arg in args {
            match arg {
                Argument::SpreadElement(spread) => self.expose(&spread.argument, end),
                arg => self.expose(arg.to_expression(), end),
            }
        }
    }

    fn expose(&mut self, expr: &Expression<'_>, end: u32) {
        match unwrap_ts_wrappers(expr) {
            Expression::ObjectExpression(object) => {
                for field in &object.properties {
                    match field {
                        ObjectPropertyKind::ObjectProperty(prop) => self.expose(&prop.value, end),
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            self.expose(&spread.argument, end);
                        }
                        ObjectPropertyKind::MethodProperty(_) => {}
                    }
                }
            }
            Expression::ArrayExpression(array) => {
                for item in &array.elements {
                    match item {
                        ArrayExpressionElement::SpreadElement(spread) => {
                            self.expose(&spread.argument, end);
                        }
                        ArrayExpressionElement::Elision(_) => {}
                        item => self.expose(item.to_expression(), end),
                    }
                }
            }
            Expression::ConditionalExpression(choice) => {
                self.expose(&choice.consequent, end);
                self.expose(&choice.alternate, end);
            }
            Expression::LogicalExpression(choice) => {
                self.expose(&choice.left, end);
                self.expose(&choice.right, end);
            }
            value => {
                if let Some(read) = Read::of(value).or_else(|| Read::base(value)) {
                    if !read.called {
                        let context = self.calls.current();
                        self.calls
                            .arguments
                            .push((self.key(&read), context.function, end));
                        self.calls.enclosing.insert(read.root.span.start, end);
                    }
                }
            }
        }
    }
}

fn is_function(kind: AstKind<'_>) -> bool {
    matches!(
        kind,
        AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
    )
}
