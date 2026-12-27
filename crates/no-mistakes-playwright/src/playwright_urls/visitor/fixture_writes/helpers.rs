use super::{BindingPattern, HashMap, HashSet, SymbolId};
use oxc_ast::ast::FormalParameters;

#[derive(Default)]
pub(super) struct Helpers {
    pub(super) arrays: HashMap<SymbolId, Vec<Vec<SymbolId>>>,
    params: HashMap<(SymbolId, usize), SymbolId>,
    pub(super) calls: Vec<(SymbolId, usize, SymbolId)>,
}

impl Helpers {
    pub(super) fn register(&mut self, id: SymbolId, params: &FormalParameters<'_>) {
        if let Some(rest) = &params.rest {
            let mut pattern = &rest.rest.argument;
            let mut offset = params.items.len();
            while let BindingPattern::ArrayPattern(array) = pattern {
                for (index, field) in array.elements.iter().enumerate() {
                    if let Some(field) = field.as_binding_pattern() {
                        self.register_field(id, offset + index, field);
                    }
                }
                offset += array.elements.len();
                let Some(next) = &array.rest else { break };
                pattern = &next.argument;
            }
            if let BindingPattern::ObjectPattern(object) = pattern {
                for field in &object.properties {
                    if let Some(index) = crate::ast::property_key_name(&field.key)
                        .and_then(|s| s.parse::<usize>().ok())
                        .and_then(|n| n.checked_add(offset))
                    {
                        self.register_field(id, index, &field.value);
                    }
                }
            }
        }
        for (index, param) in params.items.iter().enumerate() {
            self.register_field(id, index, &param.pattern);
        }
    }
    fn register_field(&mut self, id: SymbolId, index: usize, pattern: &BindingPattern<'_>) {
        let field = match pattern {
            BindingPattern::AssignmentPattern(default) => &default.left,
            other => other,
        };
        if let BindingPattern::BindingIdentifier(binding) = field {
            if let Some(symbol) = binding.symbol_id.get() {
                self.params.insert((id, index), symbol);
            }
        }
    }

    // Link after the walk so hoisted functions work too. A read-only helper
    // never seeds a write, even when it receives the whole fixture object.
    pub(super) fn connect(self, aliases: &mut HashMap<SymbolId, Vec<SymbolId>>) {
        for (callee, index, source) in self.calls {
            let mut pending = vec![callee];
            let mut seen = HashSet::new();
            while let Some(id) = pending.pop() {
                if !seen.insert(id) {
                    continue;
                }
                if let Some(param) = self.params.get(&(id, index)) {
                    aliases.entry(*param).or_default().push(source);
                } else if let Some(parents) = aliases.get(&id) {
                    pending.extend(parents);
                }
            }
        }
    }
}

impl super::Visitor<'_> {
    fn spread_sources(&self, value: &super::Expression<'_>) -> Vec<Vec<SymbolId>> {
        match value.get_inner_expression() {
            super::Expression::ArrayExpression(array) => self.array_sources(array),
            super::Expression::Identifier(id) => self
                .symbol(id)
                .and_then(|id| self.helpers.arrays.get(&id))
                .cloned()
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    pub(super) fn array_sources(
        &self,
        array: &oxc_ast::ast::ArrayExpression<'_>,
    ) -> Vec<Vec<SymbolId>> {
        let mut slots = Vec::new();
        for item in &array.elements {
            // Repeated tuple spreads can double the array at each alias.
            if slots.len() >= 256 {
                break;
            }
            if let oxc_ast::ast::ArrayExpressionElement::SpreadElement(spread) = item {
                slots.extend(
                    self.spread_sources(&spread.argument)
                        .into_iter()
                        .take(256 - slots.len()),
                );
            } else {
                slots.push(
                    item.as_expression()
                        .map(|value| self.sources(value))
                        .unwrap_or_default(),
                );
            }
        }
        slots
    }

    pub(super) fn link_arguments(
        &mut self,
        callee: SymbolId,
        call: &oxc_ast::ast::CallExpression<'_>,
    ) {
        let mut index = 0;
        for arg in &call.arguments {
            let slots = if let oxc_ast::ast::Argument::SpreadElement(spread) = arg {
                self.spread_sources(&spread.argument)
            } else if let Some(value) = arg.as_expression() {
                vec![self.sources(value)]
            } else {
                continue;
            };
            for sources in slots {
                self.helpers
                    .calls
                    .extend(sources.into_iter().map(|source| (callee, index, source)));
                index += 1;
            }
        }
    }
}
