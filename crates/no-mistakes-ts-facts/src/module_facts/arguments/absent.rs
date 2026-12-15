use super::{
    Argument, ArgumentValue, AstKind, BindingPattern, Expression, IdentifierReference,
    ObjectExpression, ObjectPropertyKind, Projector, UnaryOperator,
};
use oxc_syntax::symbol::SymbolId;

type DelaySlots = Vec<(usize, Option<String>)>;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum DelayFlag {
    Absent,
    NonNumeric,
    Incomplete,
    NeedsNumber,
    Other,
}

impl<'a> Projector<'a, '_> {
    pub(super) fn collect_delay_slot_flags(
        &mut self,
        arguments: &'a [Argument<'a>],
        spread_from: Option<usize>,
        values: &[ArgumentValue],
    ) -> (DelaySlots, DelaySlots, DelaySlots) {
        let mut absent = Vec::new();
        let mut non_numeric = Vec::new();
        let mut incomplete = Vec::new();
        let limit = spread_from.unwrap_or(arguments.len()).min(32);
        for (index, argument) in arguments.iter().take(limit).enumerate() {
            let Some(expr) = argument.as_expression() else {
                continue;
            };
            let mut record = |key: Option<String>, flag| match flag {
                DelayFlag::NeedsNumber => {
                    let value = match (&values[index], key.as_ref()) {
                        (ArgumentValue::Object(map), Some(key)) => map.get(key),
                        (value, _) => Some(value),
                    };
                    if matches!(value, Some(ArgumentValue::Unknown)) {
                        incomplete.push((index, key));
                    }
                }
                DelayFlag::Absent => absent.push((index, key)),
                DelayFlag::NonNumeric => non_numeric.push((index, key)),
                DelayFlag::Incomplete => incomplete.push((index, key)),
                DelayFlag::Other => {}
            };
            let flag = self.delay_flag(expr, 0);
            record(None, flag);
            if !matches!(values[index], ArgumentValue::Object(_)) {
                continue;
            }
            if let Some(states) = self
                .closed_object_expr(expr, 0)
                .and_then(|object| self.closed_object_flag_keys(object))
            {
                for (key, state) in states {
                    record(Some(key), state);
                }
            } else if self.remaining == 0 {
                // The object itself was classified, but its fields were skipped.
                record(None, DelayFlag::Incomplete);
            }
        }
        (absent, non_numeric, incomplete)
    }

    fn closed_object_flag_keys(
        &mut self,
        object: &'a ObjectExpression<'a>,
    ) -> Option<std::collections::BTreeMap<String, DelayFlag>> {
        let mut states = std::collections::BTreeMap::new();
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return None;
            };
            let key = (!property.key.is_computed())
                .then(|| crate::ast::property_key_name(&property.key))
                .flatten()
                .filter(|key| key != "__proto__" && key.len() <= 128)?;
            states.insert(key.into_owned(), self.delay_flag(&property.value, 0));
        }
        Some(states)
    }

    pub(super) fn delay_flag(&mut self, expr: &Expression<'a>, depth: usize) -> DelayFlag {
        if depth >= 16 || !self.take() {
            return DelayFlag::Incomplete;
        }
        match expr.get_inner_expression() {
            Expression::NumericLiteral(number) => numeric_flag(number.value),
            Expression::ArrayExpression(_)
            | Expression::ObjectExpression(_)
            | Expression::ArrowFunctionExpression(_)
            | Expression::FunctionExpression(_)
            | Expression::ClassExpression(_)
            | Expression::RegExpLiteral(_)
            | Expression::BigIntLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::TemplateLiteral(_) => DelayFlag::NonNumeric,
            Expression::UnaryExpression(unary) => match unary.operator {
                UnaryOperator::Void => DelayFlag::Absent,
                UnaryOperator::UnaryNegation | UnaryOperator::UnaryPlus => {
                    match unary.argument.get_inner_expression() {
                        Expression::NumericLiteral(number) => numeric_flag(number.value),
                        Expression::Identifier(id)
                            if self.is_unshadowed_ident(id, &["Infinity", "NaN"]) =>
                        {
                            DelayFlag::Absent
                        }
                        _ => DelayFlag::Other,
                    }
                }
                _ => DelayFlag::Other,
            },
            Expression::Identifier(id) => {
                if self.is_unshadowed_ident(id, &["undefined", "NaN", "Infinity"]) {
                    return DelayFlag::Absent;
                }
                match self.immutable_const_init(id) {
                    Some(init) => self.delay_flag(init, depth + 1),
                    None => DelayFlag::Other,
                }
            }
            _ => DelayFlag::Other,
        }
    }

    pub(super) fn closed_object_expr(
        &mut self,
        expr: &'a Expression<'a>,
        depth: usize,
    ) -> Option<&'a ObjectExpression<'a>> {
        if depth >= 16 || !self.take() {
            return None;
        }
        match expr.get_inner_expression() {
            Expression::ObjectExpression(object) if object.properties.len() <= 256 => Some(object),
            Expression::Identifier(id) => {
                let symbol = id
                    .reference_id
                    .get()
                    .and_then(|r| self.semantic.scoping().get_reference(r).symbol_id())?;
                if !self.immutable_binding(symbol) || !self.safe_uses(symbol, depth + 1) {
                    return None;
                }
                let init = self.const_init_for_symbol(symbol, id.span.start)?;
                self.closed_object_expr(init, depth + 1)
            }
            _ => None,
        }
    }

    fn is_unshadowed_ident(&self, id: &IdentifierReference<'_>, names: &[&str]) -> bool {
        names.contains(&id.name.as_str())
            && id.reference_id.get().is_some_and(|r| {
                self.semantic
                    .scoping()
                    .get_reference(r)
                    .symbol_id()
                    .is_none()
            })
    }
    fn immutable_const_init(&mut self, id: &IdentifierReference<'_>) -> Option<&'a Expression<'a>> {
        let symbol = id
            .reference_id
            .get()
            .and_then(|r| self.semantic.scoping().get_reference(r).symbol_id())
            .filter(|&symbol| self.immutable_binding(symbol))?;
        self.const_init_for_symbol(symbol, id.span.start)
    }
    fn const_init_for_symbol(
        &self,
        symbol: SymbolId,
        use_start: u32,
    ) -> Option<&'a Expression<'a>> {
        let AstKind::VariableDeclarator(decl) = self
            .semantic
            .nodes()
            .kind(self.semantic.scoping().symbol_declaration(symbol))
        else {
            return None;
        };
        let BindingPattern::BindingIdentifier(binding) = &decl.id else {
            return None;
        };
        (binding.symbol_id.get() == Some(symbol) && use_start >= decl.span.end)
            .then_some(decl.init.as_ref())
            .flatten()
    }
}
fn numeric_flag(value: f64) -> DelayFlag {
    if value.is_finite() {
        DelayFlag::NeedsNumber
    } else {
        DelayFlag::Absent
    }
}
