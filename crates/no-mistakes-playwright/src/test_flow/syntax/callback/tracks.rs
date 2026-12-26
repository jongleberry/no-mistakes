use super::CallbackParamFinder;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, CallExpression, Expression, ObjectPropertyKind,
};

#[derive(Clone, Copy)]
enum TrackMode {
    Handle,
    Constructed,
}

impl CallbackParamFinder<'_, '_> {
    pub(super) fn track_symbols(
        &mut self,
        expr: &Expression<'_>,
        symbols: Vec<oxc_semantic::SymbolId>,
    ) {
        self.track_request(expr, &symbols);
        if self.expr_is_constructed(expr) {
            self.constructed.extend(symbols.iter().copied());
        }
        if self.plain_value(expr) {
            let scope = self.semantic.scoping();
            self.value_params
                .extend(symbols.iter().copied().filter(|&id| {
                    !scope.symbol_is_mutated(id) && scope.symbol_redeclarations(id).is_empty()
                }));
        }
        self.tracked.extend(symbols);
    }

    pub(super) fn track_receiver_callback_args(&mut self, call: &CallExpression<'_>) -> bool {
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return false;
        };
        if !self.expr_tracks_handle(&member.object) {
            return false;
        }
        let name = member.property.name.as_str();
        if (matches!(name, "join" | "toString" | "toLocaleString")
            || (matches!(name, "sort" | "toSorted") && call.arguments.is_empty()))
            && !self.plain_value(&member.object)
        {
            return true;
        }
        let mut pending = false;
        for arg in &call.arguments {
            let Some(expr) = arg.as_expression() else {
                continue;
            };
            let (is_async, params) = match expr.get_inner_expression() {
                Expression::ArrowFunctionExpression(arrow) => (arrow.r#async, &arrow.params),
                Expression::FunctionExpression(func) => (func.r#async, &func.params),
                _ => continue,
            };
            let symbols = super::super::patterns::collect_param_symbols(params, self.semantic);
            let accumulator = symbols.first().copied();
            self.track_symbols(&member.object, symbols);
            if super::methods::opaque_seed(call) {
                self.value_params.retain(|id| Some(*id) != accumulator);
            }
            pending |= is_async;
        }
        if crate::test_flow::containers::is_collection_method(member.property.name.as_str()) {
            if let Some(arg) = call.arguments.first() {
                let Some(first) = arg.as_expression() else {
                    // A spread can supply the callback even when its contents are opaque.
                    return true;
                };
                let inline_fn = matches!(
                    first.get_inner_expression(),
                    Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
                );
                let safe_builtin =
                    super::builtins::is_sync_builtin_global_expr(first, self.semantic)
                        && (first.is_specific_id("Boolean") || self.plain_value(&member.object));
                if !inline_fn && !safe_builtin {
                    pending = true;
                }
            }
        }
        pending
    }

    pub(super) fn args_track_handle(&self, args: &[Argument<'_>]) -> bool {
        self.any_arg(args, TrackMode::Handle)
    }

    pub(super) fn track_write(&mut self, receiver: oxc_semantic::SymbolId, args: &[Argument<'_>]) {
        if self.args_track_handle(args) {
            self.tracked.insert(receiver);
            if self.any_arg(args, TrackMode::Constructed) {
                self.constructed.insert(receiver);
            }
        }
    }

    fn any_arg(&self, args: &[Argument<'_>], mode: TrackMode) -> bool {
        args.iter().any(|arg| match arg {
            Argument::SpreadElement(spread) => self.expr_matches(&spread.argument, mode),
            _ => arg
                .as_expression()
                .is_some_and(|expr| self.expr_matches(expr, mode)),
        })
    }

    pub(super) fn expr_tracks_handle(&self, expr: &Expression<'_>) -> bool {
        self.expr_matches(expr, TrackMode::Handle)
    }

    pub(super) fn expr_is_constructed(&self, expr: &Expression<'_>) -> bool {
        self.expr_matches(expr, TrackMode::Constructed)
    }

    fn expr_matches(&self, expr: &Expression<'_>, mode: TrackMode) -> bool {
        let mut current = expr.get_inner_expression();
        while let Expression::AwaitExpression(awaited) = current {
            current = awaited.argument.get_inner_expression();
        }
        match current {
            Expression::Identifier(id) => match mode {
                TrackMode::Handle => self.ident_in(id, &self.tracked),
                TrackMode::Constructed => self.ident_in(id, &self.constructed),
            },
            Expression::StaticMemberExpression(member) => self.expr_matches(&member.object, mode),
            Expression::ComputedMemberExpression(member) => self.expr_matches(&member.object, mode),
            Expression::CallExpression(call) => self.call_matches(call, mode),
            Expression::NewExpression(new_expr) => self.args_track_handle(&new_expr.arguments),
            other => self.nested_matches(other, mode),
        }
    }

    pub(super) fn ident_in(
        &self,
        id: &oxc_ast::ast::IdentifierReference<'_>,
        set: &no_mistakes_ts_facts::fx::FxHashSet<oxc_semantic::SymbolId>,
    ) -> bool {
        id.reference_id
            .get()
            .and_then(|ref_id| self.semantic.scoping().get_reference(ref_id).symbol_id())
            .is_some_and(|sym| set.contains(&sym))
    }

    fn call_matches(&self, call: &CallExpression<'_>, mode: TrackMode) -> bool {
        if super::builtins::forwards_handle_call(call, self.semantic)
            && self.any_arg(&call.arguments, mode)
        {
            return true;
        }
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return false;
        };
        let name = member.property.name.as_str();
        if crate::test_flow::containers::is_state_read(name) {
            return false;
        }
        if super::EVENT_VALUE_METHODS.contains(&name) {
            return self.expr_matches(&member.object, TrackMode::Constructed);
        }
        self.expr_matches(&member.object, mode)
    }

    fn nested_matches(&self, expr: &Expression<'_>, mode: TrackMode) -> bool {
        match expr {
            Expression::ArrayExpression(array) => self.array_matches(&array.elements, mode),
            Expression::ObjectExpression(object) => self.object_matches(&object.properties, mode),
            Expression::SequenceExpression(sequence) => sequence
                .expressions
                .last()
                .is_some_and(|last| self.expr_matches(last, mode)),
            Expression::ConditionalExpression(choice) => [&choice.consequent, &choice.alternate]
                .into_iter()
                .any(|branch| self.expr_matches(branch, mode)),
            Expression::LogicalExpression(logical) => [&logical.left, &logical.right]
                .into_iter()
                .any(|side| self.expr_matches(side, mode)),
            _ => false,
        }
    }

    fn array_matches(&self, elements: &[ArrayExpressionElement<'_>], mode: TrackMode) -> bool {
        elements.iter().any(|el| match el {
            ArrayExpressionElement::SpreadElement(spread) => {
                self.expr_matches(&spread.argument, mode)
            }
            _ => el
                .as_expression()
                .is_some_and(|inner| self.expr_matches(inner, mode)),
        })
    }

    fn object_matches(&self, properties: &[ObjectPropertyKind<'_>], mode: TrackMode) -> bool {
        properties.iter().any(|prop| match prop {
            ObjectPropertyKind::ObjectProperty(prop) => self.expr_matches(&prop.value, mode),
            ObjectPropertyKind::SpreadProperty(prop) => self.expr_matches(&prop.argument, mode),
            ObjectPropertyKind::MethodProperty(_) => false,
        })
    }
}
