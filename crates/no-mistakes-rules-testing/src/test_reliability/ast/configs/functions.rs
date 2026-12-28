use super::super::{bindings::Runner, Collector};
use super::combinations::Configs;
use super::returns::{collect_returns, Returned};
use super::unread::Unread;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionExpression, CallExpression, Expression, Function, FunctionBody,
    IdentifierReference, Statement,
};
use oxc_ast::AstKind;
use oxc_span::Span;

/// A function that the file declares.
#[derive(Clone, Copy)]
pub(in super::super) enum LocalFunction<'ast> {
    Arrow(&'ast ArrowFunctionExpression<'ast>),
    Function(&'ast Function<'ast>),
}

impl<'ast> LocalFunction<'ast> {
    pub(super) fn span(self) -> Span {
        match self {
            Self::Arrow(arrow) => arrow.span,
            Self::Function(function) => function.span,
        }
    }

    pub(in super::super) fn unread_configs(self) -> Configs<'ast> {
        Configs::unread_part(Unread::at(self.span()))
    }

    fn body(self) -> Option<&'ast FunctionBody<'ast>> {
        match self {
            Self::Arrow(arrow) => arrow.get_function_body(),
            Self::Function(function) => function.body.as_deref(),
        }
    }

    /// The value of a function without parameters that does nothing but return it.
    fn only_value(self) -> Option<&'ast Expression<'ast>> {
        let opaque = match self {
            Self::Arrow(arrow) => arrow.params.has_parameter(),
            Self::Function(function) => function.params.has_parameter() || function.generator,
        };
        if opaque {
            return None;
        }
        self.single_return()
    }

    pub(in super::super) fn single_return(self) -> Option<&'ast Expression<'ast>> {
        if let Self::Arrow(arrow) = self {
            if let Some(value) = arrow.get_expression() {
                return Some(value);
            }
        }
        match self.body()?.statements.as_slice() {
            [Statement::ReturnStatement(only)] => only.argument.as_ref(),
            _ => None,
        }
    }
}

impl<'ast> Collector<'_, 'ast> {
    pub(in super::super) fn local_function(
        &self,
        value: &'ast Expression<'ast>,
    ) -> Option<LocalFunction<'ast>> {
        match unwrap_ts_wrappers(self.resolve_const(value)) {
            Expression::ArrowFunctionExpression(arrow) => Some(LocalFunction::Arrow(arrow)),
            Expression::FunctionExpression(function) => Some(LocalFunction::Function(function)),
            Expression::Identifier(name) => self.declared_function(name),
            _ => None,
        }
    }

    /// The function that a name stands for, declared or held by a constant.
    pub(in super::super) fn named_function(
        &self,
        name: &IdentifierReference<'ast>,
    ) -> Option<LocalFunction<'ast>> {
        match self.bindings.constant_initializer(name) {
            Some(value) => self.local_function(value),
            None => self.declared_function(name),
        }
    }

    fn declared_function(&self, name: &IdentifierReference<'ast>) -> Option<LocalFunction<'ast>> {
        let semantic = self.bindings.semantic;
        let scope = semantic.scoping();
        let symbol = self.bindings.symbol(name)?;
        match semantic.nodes().kind(scope.symbol_declaration(symbol)) {
            AstKind::Function(function) if !scope.symbol_is_mutated(symbol) => {
                Some(LocalFunction::Function(function))
            }
            _ => None,
        }
    }

    /// What `call` returns when a reader sees it at once: a function of this
    /// file that takes nothing and is one `return`. Any other call is unread.
    pub(super) fn called_value(
        &self,
        call: &'ast CallExpression<'ast>,
    ) -> Option<&'ast Expression<'ast>> {
        let function = self.local_function(&call.callee)?;
        call.arguments.is_empty().then(|| function.only_value())?
    }

    /// The configurations of every `return` of a callback or a factory. Only the
    /// runner calls the first, so nothing is known about the parameters.
    pub(in super::super) fn returned_configs(
        &self,
        function: LocalFunction<'ast>,
        runner: Runner,
    ) -> Configs<'ast> {
        let returned = match function {
            LocalFunction::Arrow(arrow) => arrow.get_expression().map(|value| {
                vec![Returned {
                    value,
                    path: Vec::new(),
                }]
            }),
            LocalFunction::Function(_) => None,
        };
        let body = || function.body().map(collect_returns).unwrap_or_default();
        let returned = returned.unwrap_or_else(body);
        let unread = function.unread_configs();
        if returned.is_empty() {
            return unread;
        }
        let read = || {
            Configs::either(returned.into_iter().map(|returned| {
                let path = returned.path.into_iter();
                path.fold(
                    self.configs(returned.value, runner),
                    |configs, (test, taken)| self.when_choice(configs, test, taken),
                )
            }))
        };
        match function {
            LocalFunction::Arrow(arrow) => self.once(arrow, runner, unread, read),
            LocalFunction::Function(function) => self.once(function, runner, unread, read),
        }
    }
}
