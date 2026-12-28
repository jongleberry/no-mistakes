use super::{BindingPattern, HashMap, HashSet, SymbolId};
use oxc_ast::ast::FormalParameters;

#[derive(Default, Clone)]
pub(super) struct Slot {
    sources: Vec<SymbolId>,
    fields: super::fields::Selected,
    selections: super::fields::Selected,
}

#[derive(Default)]
pub(super) struct Helpers {
    pub(super) arrays: HashMap<SymbolId, Vec<Slot>>,
    rest: HashMap<SymbolId, (SymbolId, usize)>,
    pub(super) fields: super::fields::Fields,
    params: HashMap<(SymbolId, usize), SymbolId>,
    known: HashSet<SymbolId>,
    pub(super) calls: Vec<(SymbolId, usize, SymbolId)>,
}

impl Helpers {
    pub(super) fn register(&mut self, id: SymbolId, params: &FormalParameters<'_>) {
        self.known.insert(id);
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
            if let BindingPattern::BindingIdentifier(binding) = pattern {
                if let Some(symbol) = binding.symbol_id.get() {
                    self.rest.insert(id, (symbol, offset));
                }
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
        self.fields.parameter(id, index, pattern);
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

    // Link after the walk so hoisted functions work too. Locally analyzed
    // read-only helpers seed no writes. With taint_unknown, arguments to
    // helpers we cannot analyze locally count as written.
    pub(super) fn connect(
        mut self,
        aliases: &mut HashMap<SymbolId, Vec<SymbolId>>,
        written: &mut super::Writes,
        taint_unknown: bool,
    ) {
        for (callee, index, source) in self.calls {
            let mut pending = vec![callee];
            let mut seen = HashSet::new();
            let mut followed = false;
            while let Some(id) = pending.pop() {
                if !seen.insert(id) {
                    continue;
                }
                followed |= self.known.contains(&id);
                if let Some((symbol, offset)) = self.rest.get(&id) {
                    if let Some(slot) = index.checked_sub(*offset) {
                        self.fields.rest_arguments.push((*symbol, slot, source));
                    }
                }
                if let Some(param) = self.params.get(&(id, index)) {
                    aliases.entry(*param).or_default().push(source);
                } else if let Some(parents) = aliases.get(&id) {
                    pending.extend(parents);
                }
            }
            if taint_unknown && !followed {
                written.insert(source);
            }
        }
        self.fields.connect(aliases, written);
    }
}

impl super::Visitor<'_> {
    fn slot(&self, value: &super::Expression<'_>) -> Slot {
        Slot {
            sources: self.sources(value),
            fields: self.argument_fields(value),
            selections: self.member_paths(value),
        }
    }

    pub(super) fn spread_sources(&self, value: &super::Expression<'_>) -> Vec<Slot> {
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

    pub(super) fn array_sources(&self, array: &oxc_ast::ast::ArrayExpression<'_>) -> Vec<Slot> {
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
                        .map(|value| self.slot(value))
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
        if self.mergers.contains(&callee) {
            return;
        }
        let mut index = 0;
        for arg in &call.arguments {
            let slots = if let oxc_ast::ast::Argument::SpreadElement(spread) = arg {
                self.spread_sources(&spread.argument)
            } else if let Some(value) = arg.as_expression() {
                vec![self.slot(value)]
            } else {
                continue;
            };
            for slot in slots {
                if !slot.selections.is_empty() {
                    self.helpers
                        .fields
                        .forwarded
                        .push((callee, index, slot.selections));
                }
                if !slot.fields.is_empty() {
                    self.helpers.fields.calls.push((callee, index, slot.fields));
                }
                self.helpers.calls.extend(
                    slot.sources
                        .into_iter()
                        .map(|source| (callee, index, source)),
                );
                index += 1;
            }
        }
    }
}
