use super::super::{bindings::Runner, Collector};
use super::combinations::Configs;
use super::constants::ConstWrites;
use super::layers::{Layer, Source};
use super::unread::Unread;
use crate::test_reliability::Position;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrayExpressionElement, Expression};
use oxc_span::Span;

/// How many arrays one project list is read through. A constant that spreads
/// another one twice doubles the work at each step.
const MAX_ARRAYS: usize = 1000;

/// Reads the projects of one list.
pub(super) struct ProjectList<'reader, 'scope, 'ast> {
    reader: &'reader Collector<'scope, 'ast>,
    runner: Runner,
    arrays: usize,
    /// The calls that are being read.
    open: Vec<Span>,
    found: Vec<Configs<'ast>>,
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
        match unwrap_ts_wrappers(value) {
            Expression::ArrayExpression(array) if self.arrays < MAX_ARRAYS => {
                self.arrays += 1;
                for element in &array.elements {
                    self.element(element);
                }
            }
            Expression::ConditionalExpression(choice) => {
                self.branch(&choice.consequent, &choice.test, true);
                self.branch(&choice.alternate, &choice.test, false);
            }
            Expression::CallExpression(call) if !self.open.contains(&call.span) => {
                match self.reader.called_value(call) {
                    Some(list) => {
                        self.open.push(call.span);
                        self.value(list);
                        self.open.pop();
                    }
                    None => self.unread(Configs::unread(value)),
                }
            }
            read if self.reader.sets_nothing(read) => {}
            Expression::Identifier(name) => match self.reader.bindings.constant_initializer(name) {
                Some(list) => match self.reader.const_writes(name) {
                    ConstWrites::OpaqueMutation => {
                        self.unread(Configs::unread_part(Unread::at(name.span)));
                    }
                    ConstWrites::Direct { .. } => {
                        self.value(list);
                        self.unread(Configs::unread_part(Unread::at(name.span)));
                    }
                    ConstWrites::None => self.value(list),
                },
                None => self.unread(Configs::unread(value)),
            },
            _ => self.unread(Configs::unread(value)),
        }
    }

    /// Adds a part of the list that may hold any project.
    fn unread(&mut self, part: Configs<'ast>) {
        self.found.push(part.standing(Position::Projects));
    }

    /// The projects of `value`, which the list has when `test` is `taken`.
    fn branch(&mut self, value: &'ast Expression<'ast>, test: &'ast Expression<'ast>, taken: bool) {
        let before = self.found.len();
        self.value(value);
        for project in &mut self.found[before..] {
            let listed = self.reader.when_choice(project.clone(), test, taken);
            let absent = self.reader.when_choice(Configs::empty(), test, !taken);
            *project = Configs::either([listed, absent]);
        }
    }

    fn element(&mut self, element: &'ast ArrayExpressionElement<'ast>) {
        if let ArrayExpressionElement::SpreadElement(spread) = element {
            let argument = &spread.argument;
            if let Some(list) = self.reader.literal_member_value(argument) {
                if !self.reader.reads_changed(argument) {
                    self.value(list);
                    return;
                }
            }
            self.value(argument);
        } else if let Some(value) = element.as_expression() {
            // A string names another config file, which is judged on its own.
            let path = match unwrap_ts_wrappers(self.reader.resolve_const(value)) {
                Expression::StringLiteral(_) => true,
                Expression::TemplateLiteral(path) => path.expressions.is_empty(),
                _ => false,
            };
            if !path {
                let mut project = self.reader.configs(value, self.runner);
                for config in &mut project.0 {
                    if let [Layer {
                        source: Source::Unread(whole),
                        ..
                    }] = config.layers.as_mut_slice()
                    {
                        whole.position = Position::Project;
                    }
                }
                self.found.push(project);
            }
        }
    }
}
