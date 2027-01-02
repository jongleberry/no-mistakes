use super::{BTreeSet, Evidence, Expression};
use oxc_span::GetSpan;

#[derive(Clone, PartialEq)]
struct Root {
    name: String,
    initializer: Option<u32>,
}

#[derive(Clone, Default)]
pub(super) struct Writes(Vec<(Root, Vec<Option<String>>, u32)>);

impl Evidence<'_, '_> {
    pub(super) fn write(&mut self, name: &str, start: u32) {
        let mut pending = vec![name];
        let mut seen = BTreeSet::new();
        while let Some(current) = pending.pop() {
            if seen.insert(current) {
                self.locals.insert(current.to_owned(), Some(start));
                if let Some(aliases) = self.aliases.get(current) {
                    pending.extend(aliases.iter().map(String::as_str));
                }
            }
        }
    }

    // Resolve local aliases on both sides. A computed component can overlap
    // any sibling, but two different literal components cannot.
    fn path(&self, value: &Expression<'_>) -> Option<(Root, Vec<Option<String>>)> {
        let bindings = self.visible_bindings();
        let mut value = value;
        let mut keys = Vec::new();
        let mut seen = BTreeSet::new();
        loop {
            let inner = value.get_inner_expression();
            if let Some(member) = inner.as_member_expression() {
                keys.push(
                    member
                        .static_property_name()
                        .and_then(|key| key.as_str())
                        .map(str::to_owned),
                );
                value = member.object();
                continue;
            }
            let Expression::Identifier(id) = inner else {
                return None;
            };
            let name = id.name.as_str();
            if !seen.insert(name) {
                return None;
            }
            if let Some(next) = bindings.get(name).map(|expr| expr.get_inner_expression()) {
                if matches!(next, Expression::Identifier(_))
                    || next.as_member_expression().is_some()
                {
                    value = next;
                    continue;
                }
            }
            keys.reverse();
            return Some((
                Root {
                    name: name.to_owned(),
                    initializer: bindings.get(name).map(|value| value.span().start),
                },
                keys,
            ));
        }
    }

    pub(super) fn record_write(&mut self, object: &Expression<'_>, key: Option<&str>, start: u32) {
        if let Some((root, mut path)) = self.path(object) {
            if path.is_empty() && key.is_none_or(|key| self.written.tracked_keys().contains(&key)) {
                self.write(&root.name, start);
            }
            path.push(key.map(str::to_owned));
            self.changes.0.push((root, path, start));
        }
    }

    pub(in super::super) fn changed(&self, value: &Expression<'_>) -> Option<u32> {
        if self.changes.0.is_empty() {
            return None;
        }
        let (name, base_path) = self.path(value)?;
        self.written.tracked_keys().iter().find_map(|tracked| {
            let mut path = base_path.clone();
            path.push(Some((*tracked).into()));
            self.changes.0.iter().find_map(|(root, written, start)| {
                (root == &name
                    && written
                        .iter()
                        .zip(&path)
                        .all(|(a, b)| a.is_none() || b.is_none() || a == b))
                .then_some(*start)
            })
        })
    }
}

impl<'a> Evidence<'_, 'a> {
    /// Keep both sides of a possible reassignment. Reuse member lookup so a
    /// mount on a sibling never counts as evidence for the selected property.
    pub(super) fn returned_value(&self, value: &Expression<'a>) -> Option<u32> {
        self.result(value).or_else(|| {
            if self.replacements.is_empty() {
                return None;
            }
            let mut bindings = self.bindings.clone();
            for &(name, replacement) in &self.replacements {
                bindings.insert(name.to_owned(), replacement);
                let mut branch = Evidence::new(self.program, &bindings, self.written);
                branch.functions.clone_from(&self.functions);
                branch.active.clone_from(&self.active);
                branch.changes.clone_from(&self.changes);
                if let Some(start) = branch.result(value) {
                    return Some(start);
                }
            }
            None
        })
    }
}
