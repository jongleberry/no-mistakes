//! A call can expose more than a bare identifier to mutation. Keep the
//! execution context of each projection until aliases have been resolved.
mod arguments;
use super::setters::{ArgumentPath, Invocation};
use super::{Binding, FragmentBindings, Key, Read};
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectPropertyKind};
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
}

#[derive(Default)]
pub(in crate::embedded::tags::fragments) struct Calls {
    stack: Vec<Context>,
    boundaries: std::collections::BTreeMap<u32, Context>,
    pub(super) instances: FxHashMap<Binding, Binding>,
    pub(super) rest: FxHashMap<Binding, Binding>,
    pub(super) parameters: FxHashMap<Binding, Vec<Binding>>,
    pub(super) arguments: Vec<(ArgumentPath, Key)>,
    pub(super) assignments: Vec<(Key, Invocation)>,
}

impl Calls {
    // Only a computed member store mutates its receiver. Rebinding a
    // parameter can also mark it opaque but never reaches its caller.
    pub(in crate::embedded::tags::fragments) fn dynamic_write(&mut self, key: Key, end: u32) {
        self.assignments.push((
            key,
            Invocation {
                whole: true,
                end,
                function: self.current().function,
            },
        ));
    }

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
    pub(in crate::embedded::tags::fragments) fn enter<'a>(
        &mut self,
        kind: AstKind<'a>,
        names: &FxHashMap<u32, Binding>,
        arrays: &mut arguments::Arrays<'a>,
    ) {
        if kind.is_iteration_statement() || is_function(kind) {
            let span = kind.span();
            let mut context = self.calls.current();
            if is_function(kind) {
                self.register_setter(kind, names);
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
        let (callee, args, end) = match kind {
            AstKind::Class(class) => return self.class_setters(class),
            AstKind::VariableDeclarator(var) => return self.setter_instance(var),
            AstKind::ArrayExpression(array) => {
                arrays.insert(array.span.start, array);
                return;
            }
            AstKind::CallExpression(call) => (&call.callee, &call.arguments, call.span.end),
            AstKind::NewExpression(new) => (&new.callee, &new.arguments, new.span.end),
            _ => return,
        };
        let site = Invocation {
            function: self.calls.current().function,
            end,
            whole: false,
        };
        let callee = unwrap_ts_wrappers(callee);
        if callee.is_specific_member_access("Object", "assign") {
            self.assign_fields(callee, args, site);
        } else if let Some(member) = callee.as_member_expression() {
            self.array_write(member, args, site, arrays);
        }
        let Some(name) = self.setter_callee(callee) else {
            return;
        };
        for slot in self.slots(args, arrays) {
            let mut arg = ArgumentPath::new(name.clone(), slot.pos.index, site);
            arg.open = slot.pos.open;
            arg.collection = slot.collection;
            self.expose(slot.value, &mut arg, arrays);
        }
    }

    fn expose<'a>(
        &mut self,
        expr: &'a Expression<'a>,
        arg: &mut ArgumentPath,
        arrays: &arguments::Arrays<'a>,
    ) {
        match unwrap_ts_wrappers(expr) {
            Expression::ObjectExpression(object) => {
                for field in &object.properties {
                    if let ObjectPropertyKind::SpreadProperty(spread) = field {
                        // A shallow copy shares children, never its own slots.
                        let previous = arg.copied;
                        arg.copied = Some(arg.prefix.len());
                        self.expose(&spread.argument, arg, arrays);
                        arg.copied = previous;
                    } else if let ObjectPropertyKind::ObjectProperty(prop) = field {
                        if let Some(name) = property_key_name(&prop.key) {
                            arg.prefix
                                .push(super::setters::Selector::Name(name.to_string()));
                            self.expose(&prop.value, arg, arrays);
                            arg.prefix.pop();
                        }
                    }
                }
            }
            Expression::ArrayExpression(_) => self.nested(expr, arg, arrays),
            Expression::ConditionalExpression(choice) => {
                self.expose(&choice.consequent, arg, arrays);
                self.expose(&choice.alternate, arg, arrays);
            }
            Expression::LogicalExpression(choice) => {
                self.expose(&choice.left, arg, arrays);
                self.expose(&choice.right, arg, arrays);
            }
            value => {
                if let Some(read) = Read::of(value).or_else(|| Read::base(value)) {
                    if !read.called {
                        self.calls.arguments.push((arg.clone(), self.key(&read)));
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
