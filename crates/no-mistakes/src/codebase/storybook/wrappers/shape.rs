//! What a value is when it is rendered or called, as far as one module shows.
use super::body::{Body, Values};
use oxc_ast::ast::{Class, ExportDefaultDeclarationKind, Expression, Function, Program, Statement};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    /// A component after this many calls; 0 is a component itself.
    Component(usize),
    /// Rendered output, such as JSX.
    Element,
    /// `null`, `undefined` or no value.
    Nothing,
    /// Certain to be neither a component nor a function that returns one.
    Other,
    Unknown,
}

impl Shape {
    /// The shape of a value that is one or the other.
    pub(super) fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::Element, _) | (_, Self::Element) => Self::Element,
            (Self::Nothing, known) | (known, Self::Nothing) => known,
            (left, right) if left == right => left,
            _ => Self::Unknown,
        }
    }

    /// The shape of the result of a call.
    pub(super) fn called(self) -> Self {
        match self {
            Self::Component(0) => Self::Element,
            Self::Component(calls) => Self::Component(calls - 1),
            Self::Other => Self::Other,
            _ => Self::Unknown,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Value<'b, 'a> {
    Expression(&'b Expression<'a>),
    Function(&'b Function<'a>),
    Class(&'b Class<'a>),
    /// A parameter, a `let`, or a part of a pattern.
    Unread,
}

pub(super) struct Scope<'s, 'b, 'a> {
    outer: Option<&'s Scope<'s, 'b, 'a>>,
    values: Values<'b, 'a>,
}

impl<'s, 'b, 'a> Scope<'s, 'b, 'a> {
    pub(super) fn module(program: &'b Program<'a>) -> Self {
        let mut body = Body::default();
        for statement in &program.body {
            match statement {
                Statement::ExportDeclaration(export) => body.declare(&export.declaration),
                Statement::ExportDefaultDeclaration(export) => {
                    let (id, value) = match &export.declaration {
                        ExportDefaultDeclarationKind::FunctionDeclaration(it) => {
                            (&it.id, Value::Function(it))
                        }
                        ExportDefaultDeclarationKind::ClassDeclaration(it) => {
                            (&it.id, Value::Class(it))
                        }
                        _ => continue,
                    };
                    if let Some(id) = id {
                        body.insert(id.name.as_str(), value);
                    }
                }
                other => body.read(other),
            }
        }
        Self {
            outer: None,
            values: body.values,
        }
    }

    pub(super) fn nested<'n>(&'n self, values: Values<'b, 'a>) -> Scope<'n, 'b, 'a>
    where
        's: 'n,
    {
        Scope {
            outer: Some(self),
            values,
        }
    }

    pub(super) fn is_nested(&self) -> bool {
        self.outer.is_some()
    }

    pub(super) fn find(&self, name: &str) -> Option<Value<'b, 'a>> {
        self.resolve(name).map(|(value, _)| value)
    }

    /// Also gives the scope that declares the name, where its value is read.
    pub(super) fn resolve(&self, name: &str) -> Option<(Value<'b, 'a>, &Self)> {
        match self.values.get(name) {
            Some(value) => Some((*value, self)),
            None => self.outer?.resolve(name),
        }
    }
}

/// The value of `export default`, read through a name.
pub(super) fn default_value<'b, 'a>(
    declaration: &'b ExportDefaultDeclarationKind<'a>,
    scope: &Scope<'_, 'b, 'a>,
) -> Option<Value<'b, 'a>> {
    match declaration {
        ExportDefaultDeclarationKind::FunctionDeclaration(it) => Some(Value::Function(it)),
        ExportDefaultDeclarationKind::ClassDeclaration(it) => Some(Value::Class(it)),
        other => match other.as_expression()?.get_inner_expression() {
            Expression::Identifier(id) => scope.find(id.name.as_str()),
            value => Some(Value::Expression(value)),
        },
    }
}
