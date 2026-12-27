use super::{BindingPattern, Expression, HashMap, HashSet, SymbolId, Visitor};
use oxc_ast::ast::ObjectPropertyKind;

type Path = Vec<Option<String>>;
pub(super) type Selected = Vec<(Path, SymbolId)>;

#[derive(Default)]
pub(super) struct Fields {
    parameters: HashMap<(SymbolId, usize), Selected>,
    writes: HashMap<SymbolId, Vec<Path>>,
    objects: HashMap<SymbolId, Selected>,
    pub(super) calls: Vec<(SymbolId, usize, Selected)>,
}

impl Fields {
    pub(super) fn parameter(&mut self, id: SymbolId, index: usize, pattern: &BindingPattern<'_>) {
        let mut pending = vec![(pattern, Path::new())];
        while let Some((pattern, path)) = pending.pop() {
            match pattern {
                BindingPattern::BindingIdentifier(binding) => {
                    if let Some(symbol) = binding.symbol_id.get() {
                        self.parameters
                            .entry((id, index))
                            .or_default()
                            .push((path, symbol));
                    }
                }
                BindingPattern::AssignmentPattern(default) => pending.push((&default.left, path)),
                BindingPattern::ObjectPattern(fields) => {
                    for field in &fields.properties {
                        let mut nested = path.clone();
                        nested.push(
                            crate::ast::property_key_name(&field.key).map(|key| key.into_owned()),
                        );
                        pending.push((&field.value, nested));
                    }
                }
                BindingPattern::ArrayPattern(fields) => {
                    for (index, item) in fields.elements.iter().enumerate() {
                        if let Some(field) = item.as_binding_pattern() {
                            let mut nested = path.clone();
                            nested.push(Some(index.to_string()));
                            pending.push((field, nested));
                        }
                    }
                }
            }
        }
    }

    pub(super) fn connect(
        self,
        aliases: &mut HashMap<SymbolId, Vec<SymbolId>>,
        written: &mut super::Writes,
    ) {
        for (callee, index, values) in self.calls {
            let mut pending = vec![callee];
            let mut seen = HashSet::new();
            while let Some(id) = pending.pop() {
                if !seen.insert(id) {
                    continue;
                }
                if let Some(fields) = self.parameters.get(&(id, index)) {
                    for (path, param) in fields {
                        for (actual, source) in &values {
                            if actual.len() < path.len()
                                || !matches_path(path, &actual[..path.len()])
                            {
                                continue;
                            }
                            let suffix = &actual[path.len()..];
                            if suffix.is_empty() {
                                aliases.entry(*param).or_default().push(*source);
                            } else if self.writes.get(param).is_some_and(|paths| {
                                paths.iter().any(|write| matches_path(write, suffix))
                            }) {
                                written.insert(*source);
                            }
                        }
                    }
                } else if let Some(parents) = aliases.get(&id) {
                    pending.extend(parents);
                }
            }
        }
    }
}

fn matches_path(left: &[Option<String>], right: &[Option<String>]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|(a, b)| a.is_none() || b.is_none() || a == b)
}

impl Visitor<'_> {
    pub(super) fn record_member_path(&mut self, value: &Expression<'_>) {
        let mut inner = value.get_inner_expression();
        let mut path = Path::new();
        while let Some(member) = inner.as_member_expression() {
            let key = match inner {
                Expression::ComputedMemberExpression(index) => {
                    match index.expression.get_inner_expression() {
                        Expression::NumericLiteral(number) => Some(number.value.to_string()),
                        _ => member
                            .static_property_name()
                            .and_then(|key| key.as_str())
                            .map(str::to_owned),
                    }
                }
                _ => member
                    .static_property_name()
                    .and_then(|key| key.as_str())
                    .map(str::to_owned),
            };
            path.push(key);
            inner = member.object().get_inner_expression();
        }
        if path.is_empty() {
            return;
        }
        path.reverse();
        for root in self.sources(inner) {
            self.helpers
                .fields
                .writes
                .entry(root)
                .or_default()
                .push(path.clone());
        }
    }

    pub(super) fn remember_fields(&mut self, id: SymbolId, value: &Expression<'_>) {
        let fields = self.argument_fields(value);
        if !fields.is_empty() {
            self.helpers.fields.objects.insert(id, fields);
        }
    }

    pub(super) fn argument_fields(&self, value: &Expression<'_>) -> Selected {
        let mut pending = vec![(value, Path::new(), false)];
        let mut fields = Selected::new();
        while let Some((value, path, copy)) = pending.pop() {
            match value.get_inner_expression() {
                Expression::ObjectExpression(object) => {
                    for entry in &object.properties {
                        match entry {
                            ObjectPropertyKind::ObjectProperty(prop) => {
                                let mut nested = path.clone();
                                nested.push(
                                    crate::ast::property_key_name(&prop.key)
                                        .map(|key| key.into_owned()),
                                );
                                pending.push((&prop.value, nested, false));
                            }
                            ObjectPropertyKind::SpreadProperty(spread) => {
                                pending.push((&spread.argument, path.clone(), true));
                            }
                            _ => {}
                        }
                    }
                }
                Expression::ArrayExpression(array) => {
                    for (index, item) in array.elements.iter().enumerate() {
                        if let Some(item) = item.as_expression() {
                            let mut nested = path.clone();
                            nested.push(Some(index.to_string()));
                            pending.push((item, nested, false));
                        }
                    }
                }
                _ => {
                    for source in self.sources(value) {
                        if !copy && !path.is_empty() {
                            fields.push((path.clone(), source));
                        }
                        if let Some(children) = self.helpers.fields.objects.get(&source) {
                            for (suffix, child) in
                                children.iter().take(1024usize.saturating_sub(fields.len()))
                            {
                                let mut nested = path.clone();
                                nested.extend_from_slice(suffix);
                                fields.push((nested, *child));
                            }
                        }
                    }
                }
            }
        }
        fields.sort_unstable();
        fields.dedup();
        fields
    }
}
