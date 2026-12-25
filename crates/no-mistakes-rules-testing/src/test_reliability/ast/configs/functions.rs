use super::super::{bindings::Runner, Collector};
use super::combinations::Configs;
use super::returns::{collect_returns, Returned};
use super::unread::Unread;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionExpression, CallExpression, Expression, FormalParameters, Function, FunctionBody,
    IdentifierReference,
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

    pub(super) fn params(self) -> &'ast FormalParameters<'ast> {
        match self {
            Self::Arrow(arrow) => &arrow.params,
            Self::Function(function) => &function.params,
        }
    }

    fn body(self) -> Option<&'ast FunctionBody<'ast>> {
        match self {
            Self::Arrow(arrow) => arrow.get_function_body(),
            Self::Function(function) => function.body.as_deref(),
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
        match self.initializer(name) {
            Some(value) => self.local_function(value),
            None => self.declared_function(name),
        }
    }

    pub(super) fn declared_function(
        &self,
        name: &IdentifierReference<'ast>,
    ) -> Option<LocalFunction<'ast>> {
        let scope = self.bindings.semantic.scoping();
        let symbol = self.bindings.symbol(name)?;
        match self
            .bindings
            .semantic
            .nodes()
            .kind(scope.symbol_declaration(symbol))
        {
            AstKind::Function(function) if !scope.symbol_is_mutated(symbol) => {
                Some(LocalFunction::Function(function))
            }
            _ => None,
        }
    }

    /// Every value that `function` returns.
    pub(super) fn returned(&self, function: LocalFunction<'ast>) -> Vec<Returned<'ast>> {
        if let LocalFunction::Arrow(arrow) = function {
            if let Some(value) = arrow.get_expression() {
                return vec![Returned {
                    value,
                    path: Vec::new(),
                }];
            }
        }
        function.body().map_or_else(Vec::new, |body| {
            collect_returns(body, self.bindings.semantic.nodes())
        })
    }

    /// The configurations of every `return` of a function.
    pub(in super::super) fn returned_configs(
        &self,
        function: LocalFunction<'ast>,
        runner: Runner,
    ) -> Configs<'ast> {
        let returned = self.returned(function);
        if returned.is_empty() {
            return Configs::unread_part(Unread::at(function.span()));
        }
        Configs::either(returned.into_iter().map(|returned| {
            let path = returned.path.into_iter();
            path.fold(
                self.configs(returned.value, runner),
                |configs, (test, taken)| configs.when(test, taken),
            )
        }))
    }

    /// What a call of a function in this file returns.
    pub(super) fn called_configs(
        &self,
        call: &'ast CallExpression<'ast>,
        runner: Runner,
    ) -> Option<Configs<'ast>> {
        let function = self.local_function(&call.callee)?;
        self.in_call(function, Some(call), runner, || {
            self.returned_configs(function, runner)
        })
    }

    /// Runs `read` with the parameters of `function` bound to what `call`
    /// passes. None when the function calls itself or is one call too
    /// many.
    pub(super) fn in_call<T>(
        &self,
        function: LocalFunction<'ast>,
        call: Option<&'ast CallExpression<'ast>>,
        runner: Runner,
        read: impl FnOnce() -> T,
    ) -> Option<T> {
        let known = &self.read_constants;
        let id = function.span().start;
        if !known.step() || known.active.borrow().contains(&id) {
            return None;
        }
        if let Some(call) = call {
            self.bind_arguments(function, call, runner);
        }
        known.active.borrow_mut().push(id);
        let result = read();
        known.active.borrow_mut().pop();
        Some(result)
    }
}
