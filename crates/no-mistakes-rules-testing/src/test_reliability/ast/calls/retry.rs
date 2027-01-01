use super::super::bindings::Runner;
use super::super::configs::RetryOverride;
use super::super::literal_object;
use super::{Choices, Collector, Shape, TestCall};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_span::GetSpan;

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn retry_arguments(
        &mut self,
        call: &'ast CallExpression<'ast>,
        kind: TestCall,
        choices: &Choices<'ast>,
    ) {
        if let TestCall::BunRetry { inherits } = kind {
            self.bun_retry_arguments(call, choices, inherits);
            return;
        }
        for argument in call.arguments.iter().skip(1) {
            let Some(expression) = argument.as_expression() else {
                continue;
            };
            if let Some(options) = literal_object(expression) {
                self.property_retry("Vitest retry", options, choices);
            }
        }
    }

    fn bun_retry_arguments(
        &mut self,
        call: &'ast CallExpression<'ast>,
        choices: &Choices<'ast>,
        inherits: bool,
    ) {
        let default = |collector: &mut Self, shape, span| {
            if inherits {
                collector.record(shape, span, None);
            }
        };
        // A spread can supply both the callback and its options.
        if let Some(spread) = call.arguments.iter().take(2).find(|arg| arg.is_spread()) {
            default(self, Shape::BunDefaultUncertain, spread.span());
            return;
        }
        let [_, second, third, ..] = call.arguments.as_slice() else {
            default(self, Shape::BunDefault, call.callee.span());
            return;
        };
        let options = match self.argument_value_shape(second) {
            ValueShape::Function => third,
            ValueShape::Other => second,
            ValueShape::Unknown => match self.argument_value_shape(third) {
                ValueShape::Function => second,
                ValueShape::Other => third,
                ValueShape::Unknown => {
                    default(self, Shape::BunDefaultUncertain, second.span());
                    return;
                }
            },
        };
        let start = self.locations.len();
        let state = self.bun_options_override(options, choices);
        if options
            .as_expression()
            .is_some_and(|expr| matches!(unwrap_ts_wrappers(expr), Expression::Identifier(_)))
        {
            let unread = Shape::UnreadRetry("Bun retry", crate::test_reliability::Position::Test);
            for location in &mut self.locations[start..] {
                if matches!(
                    location.shape,
                    Shape::Retry(_, None) | Shape::ReplaceableRetry(_, None)
                ) {
                    location.shape = unread;
                }
            }
            if self.locations.len() == start && matches!(state, RetryOverride::Uncertain) {
                self.record(unread, options.span(), None);
            }
        }
        match state {
            RetryOverride::Absent => default(self, Shape::BunDefault, call.callee.span()),
            RetryOverride::Proven => {}
            RetryOverride::Uncertain => {
                default(self, Shape::BunDefaultUncertain, options.span());
            }
        }
    }

    fn argument_value_shape(&self, argument: &'ast Argument<'ast>) -> ValueShape {
        let Some(expression) = argument.as_expression() else {
            return ValueShape::Unknown;
        };
        let resolved = self.resolve_const(expression);
        if self.local_function(resolved).is_some() {
            return ValueShape::Function;
        }
        match unwrap_ts_wrappers(resolved) {
            Expression::ObjectExpression(_) => ValueShape::Other,
            value if numeric_timeout(value) => ValueShape::Other,
            _ => ValueShape::Unknown,
        }
    }

    fn bun_options_override(
        &mut self,
        argument: &'ast Argument<'ast>,
        choices: &Choices<'ast>,
    ) -> RetryOverride {
        let Some(expression) = argument.as_expression() else {
            return RetryOverride::Uncertain;
        };
        let resolved = self.resolve_const(expression);
        if numeric_timeout(resolved) || no_options(resolved) {
            return RetryOverride::Absent;
        }
        let configs = self.configs(expression, Runner::Bun);
        self.retry_override(configs, choices)
    }
}

enum ValueShape {
    Function,
    Other,
    Unknown,
}

fn numeric_timeout(expression: &Expression<'_>) -> bool {
    let mut pending = vec![expression];
    while let Some(value) = pending.pop() {
        match unwrap_ts_wrappers(value) {
            Expression::NumericLiteral(_) => {}
            Expression::BinaryExpression(binary)
                if binary.operator.is_arithmetic() || binary.operator.is_bitwise() =>
            {
                pending.push(&binary.right);
                pending.push(&binary.left);
            }
            Expression::UnaryExpression(unary) if unary.operator.is_arithmetic() => {
                pending.push(&unary.argument);
            }
            _ => return false,
        }
    }
    true
}

fn no_options(expression: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(expression) {
        Expression::NullLiteral(_) | Expression::BooleanLiteral(_) => true,
        Expression::Identifier(identifier) => identifier.name == "undefined",
        _ => false,
    }
}

impl Collector<'_, '_> {
    /// Defer the runner decision until the local module's export is available.
    pub(super) fn local_registration(
        &self,
        call: &CallExpression<'_>,
    ) -> Option<(TestCall, super::Origin, Option<super::PendingPlaywright>)> {
        use oxc_ast::AstKind;
        // A registration needs a callback. A zero-argument options factory
        // inside a registration cannot itself register a test.
        call.arguments.first()?;
        let Expression::Identifier(id) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        let semantic = self.bindings.semantic;
        let symbol = semantic
            .scoping()
            .get_reference(id.reference_id.get()?)
            .symbol_id()?;
        let declaration = semantic.scoping().symbol_declaration(symbol);
        let AstKind::ImportSpecifier(spec) = semantic.nodes().kind(declaration) else {
            return None;
        };
        let AstKind::ImportDeclaration(import) = semantic.nodes().parent_kind(declaration) else {
            return None;
        };
        let source = no_mistakes_ts_facts::ast::js_literal(&import.source);
        if !source.starts_with('.') || import.import_kind.is_type() || spec.import_kind.is_type() {
            return None;
        }
        let pending = super::PendingPlaywright {
            import: Some(super::ImportRef::new(
                &source,
                spec.imported.name().as_str(),
            )),
            ..Default::default()
        };
        Some((
            TestCall::BunRetry { inherits: true },
            super::Origin::Standard,
            Some(pending),
        ))
    }
}
