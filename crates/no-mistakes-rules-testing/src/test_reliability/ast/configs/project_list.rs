use super::super::{bindings::Runner, Collector};
use super::combinations::Configs;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, ArrayExpressionElement, CallExpression, Expression};
use oxc_span::Span;
use oxc_syntax::operator::LogicalOperator;

/// How many arrays one project list is read through. A constant that spreads
/// another one twice doubles the work at each step.
const MAX_ARRAYS: usize = 1000;

/// Reads the projects of one list.
pub(super) struct ProjectList<'reader, 'scope, 'ast> {
    reader: &'reader Collector<'scope, 'ast>,
    runner: Runner,
    arrays: usize,
    open: Vec<Span>,
    found: Vec<Configs<'ast>>,
}

/// The name and the list of a call such as `browsers.map(...)`.
fn list_method<'ast>(
    call: &'ast CallExpression<'ast>,
) -> Option<(&'ast str, &'ast Expression<'ast>)> {
    let member = call.callee.as_member_expression()?;
    let name = member.static_property_name()?.as_str()?;
    let known = [
        "map", "flatMap", "filter", "slice", "flat", "sort", "reverse", "concat",
    ];
    known.contains(&name).then(|| (name, member.object()))
}

impl<'reader, 'scope, 'ast> ProjectList<'reader, 'scope, 'ast> {
    pub(super) fn read(
        reader: &'reader Collector<'scope, 'ast>,
        value: &'ast Expression<'ast>,
        runner: Runner,
    ) -> Vec<Configs<'ast>> {
        let mut list = Self {
            reader,
            runner,
            arrays: 0,
            open: Vec::new(),
            found: Vec::new(),
        };
        list.value(value);
        list.found
    }

    fn value(&mut self, value: &'ast Expression<'ast>) {
        match unwrap_ts_wrappers(self.reader.resolve_const(value)) {
            Expression::ArrayExpression(array) if self.arrays < MAX_ARRAYS => {
                self.arrays += 1;
                for element in &array.elements {
                    self.element(element);
                }
            }
            Expression::ConditionalExpression(choice) => {
                self.branch(&choice.consequent, &[(&choice.test, true)]);
                self.branch(&choice.alternate, &[(&choice.test, false)]);
            }
            Expression::LogicalExpression(choice) if choice.operator == LogicalOperator::And => {
                self.branch(&choice.right, &[(&choice.left, true)]);
            }
            // A list that is made from itself, as in `const all = all.flat()`, is unread.
            Expression::CallExpression(call) if !self.open.contains(&call.span) => {
                self.open.push(call.span);
                if !self.called(call) {
                    self.found.push(Configs::unread(value));
                }
                self.open.pop();
            }
            read if self.reader.sets_nothing(read) => {}
            _ => self.found.push(Configs::unread(value)),
        }
    }

    /// The projects of `value`, which the list has when all of `path` holds.
    fn branch(&mut self, value: &'ast Expression<'ast>, path: &[(&'ast Expression<'ast>, bool)]) {
        let before = self.found.len();
        self.value(value);
        for project in &mut self.found[before..] {
            let listed = path.iter().fold(project.clone(), |listed, (test, taken)| {
                listed.when(test, *taken)
            });
            let absent = path
                .iter()
                .map(|(test, taken)| Configs::empty().when(test, !taken));
            *project = Configs::either(std::iter::once(listed).chain(absent));
        }
    }

    /// Reads a list that a call makes in this file. False when it does not.
    fn called(&mut self, call: &'ast CallExpression<'ast>) -> bool {
        let reader = self.reader;
        if let Some(function) = reader.local_function(&call.callee) {
            let returned = reader.returned(function);
            let read = reader.in_call(function, Some(call), self.runner, || {
                for returned in &returned {
                    self.branch(returned.value, &returned.path);
                }
            });
            return read.is_some() && !returned.is_empty();
        }
        let Some((name, list)) = list_method(call) else {
            return false;
        };
        let argument = call.arguments.first().and_then(Argument::as_expression);
        match (name, argument) {
            // Each project is what the callback returns.
            ("map" | "flatMap", Some(callback)) => {
                let Some(function) = reader.local_function(callback) else {
                    return false;
                };
                let before = self.found.len();
                self.value(list);
                let elements = self.found.split_off(before);
                reader.bind_element(function, elements, self.runner);
                let returned = reader.returned(function);
                let read = reader.in_call(function, None, self.runner, || {
                    for returned in &returned {
                        self.item(returned.value);
                    }
                });
                read.is_some() && !returned.is_empty()
            }
            ("filter" | "slice" | "flat" | "sort" | "reverse", _) => {
                self.value(list);
                true
            }
            ("concat", _) => {
                self.value(list);
                for argument in &call.arguments {
                    match argument.as_expression() {
                        Some(value) => self.item(value),
                        None => return false,
                    }
                }
                true
            }
            _ => false,
        }
    }

    fn element(&mut self, element: &'ast ArrayExpressionElement<'ast>) {
        if let ArrayExpressionElement::SpreadElement(spread) = element {
            self.value(&spread.argument);
        } else if let Some(value) = element.as_expression() {
            self.item(value);
        }
    }

    /// One project, or a list of them where the caller joins lists.
    fn item(&mut self, value: &'ast Expression<'ast>) {
        match unwrap_ts_wrappers(self.reader.resolve_const(value)) {
            // A string names another config file, which is judged on its own.
            Expression::StringLiteral(_) | Expression::TemplateLiteral(_) => {}
            _ if self.is_list(value) => self.value(value),
            _ => self.found.push(self.reader.configs(value, self.runner)),
        }
    }

    /// Whether `value` stands for a list, as `phones()` in `desktop.concat(phones())`.
    fn is_list(&self, value: &'ast Expression<'ast>) -> bool {
        let reader = self.reader;
        match unwrap_ts_wrappers(reader.resolve_const(value)) {
            Expression::ArrayExpression(_) => true,
            Expression::ConditionalExpression(choice) => {
                self.is_list(&choice.consequent) || self.is_list(&choice.alternate)
            }
            Expression::CallExpression(call) => match reader.local_function(&call.callee) {
                Some(function) => {
                    let returned = reader.returned(function);
                    let list = reader.in_call(function, None, self.runner, || {
                        returned.iter().any(|value| self.is_list(value.value))
                    });
                    list == Some(true)
                }
                None => list_method(call).is_some(),
            },
            _ => false,
        }
    }
}
