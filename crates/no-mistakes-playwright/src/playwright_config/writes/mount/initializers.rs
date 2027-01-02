use super::{BTreeMap, Expression, MountWrites};
use oxc_ast::ast::ObjectPropertyKind;
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;

pub(super) type Index = BTreeMap<u32, (SymbolId, Vec<Option<String>>)>;

impl MountWrites {
    /// Function arguments may resolve to an initializer before the selected
    /// path is known. Retain the source symbol and path for literal children.
    pub(super) fn index_initializer(&mut self, symbol: SymbolId, value: &Expression<'_>) {
        if !self.origins.has_writes() {
            return;
        }
        let mut pending = vec![(value, Vec::new())];
        while let Some((value, path)) = pending.pop() {
            let inner = value.get_inner_expression();
            let mut child = |key, value| {
                if path.len() >= 16 {
                    return;
                }
                let mut next = path.clone();
                next.push(key);
                pending.push((value, next));
            };
            match inner {
                Expression::ObjectExpression(object) => {
                    for entry in &object.properties {
                        if let ObjectPropertyKind::ObjectProperty(field) = entry {
                            child(
                                crate::ast::property_key_name(&field.key)
                                    .map(|key| key.into_owned()),
                                &field.value,
                            );
                        }
                    }
                }
                Expression::ArrayExpression(array) => {
                    for (index, entry) in array.elements.iter().enumerate() {
                        if let Some(item) = entry.as_expression() {
                            child(Some(index.to_string()), item);
                        }
                    }
                }
                _ => continue,
            }
            self.initializers.insert(inner.span().start, (symbol, path));
        }
    }

    pub(crate) fn first_changed_slot(&self, start: u32) -> Option<usize> {
        let (symbol, prefix) = self.initializers.get(&start)?;
        self.origins.first_index(*symbol, prefix)
    }

    pub(crate) fn changed_initializer(&self, start: u32, keys: &[Option<String>]) -> bool {
        self.initializers
            .get(&start)
            .is_some_and(|(symbol, prefix)| {
                let mut selected = keys.to_vec();
                selected.extend(prefix.iter().rev().cloned());
                self.origins.changed(*symbol, &selected, self.tracked_keys)
            })
    }
}
