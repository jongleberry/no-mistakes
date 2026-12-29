use super::{BindingPattern, Expression, HashMap, HashSet, SymbolId, Visitor};
use oxc_ast::ast::ObjectPropertyKind;

mod paths;
type Path = Vec<Option<String>>;
pub(super) type Selected = Vec<(Path, SymbolId)>;

#[derive(Default)]
pub(super) struct Fields {
    rest: HashSet<SymbolId>,
    offsets: no_mistakes_ts_facts::fx::FxHashMap<SymbolId, usize>,
    pub(super) rest_arguments: Vec<(SymbolId, usize, SymbolId)>,
    pub(super) forwarded: Vec<(SymbolId, usize, Selected)>,
    parameters: HashMap<(SymbolId, usize), Selected>,
    paths: HashMap<SymbolId, Selected>,
    writes: HashMap<SymbolId, Vec<Path>>,
    objects: HashMap<SymbolId, Selected>,
    pub(super) calls: Vec<(SymbolId, usize, Selected)>,
}

impl Fields {
    pub(super) fn seed_base(&mut self, id: SymbolId) {
        self.writes.entry(id).or_default().push(Path::new());
    }

    pub(super) fn parameter(&mut self, id: SymbolId, index: usize, pattern: &BindingPattern<'_>) {
        let bindings = self.bindings(pattern);
        self.parameters
            .entry((id, index))
            .or_default()
            .extend(bindings);
    }

    pub(super) fn connect(
        mut self,
        aliases: &mut HashMap<SymbolId, Vec<SymbolId>>,
        written: &mut super::Writes,
    ) {
        // Link symbolic selections before propagating writes. A helper
        // parameter need not have a concrete initializer in this scope.
        for (callee, index, selections) in self.forwarded.drain(..) {
            let mut pending = vec![callee];
            let mut seen = HashSet::new();
            while let Some(id) = pending.pop() {
                if !seen.insert(id) {
                    continue;
                }
                if let Some(params) = self.parameters.get(&(id, index)) {
                    for (suffix, param) in params {
                        for (prefix, root) in &selections {
                            let mut path = prefix.clone();
                            path.extend_from_slice(suffix);
                            self.paths.entry(*param).or_default().push((path, *root));
                        }
                    }
                } else if let Some(parents) = aliases.get(&id) {
                    pending.extend(parents);
                }
            }
        }
        self.propagate(aliases, written);
        // A rest parameter is a fresh array of the original arguments.
        // Match slots after aliases and forwarded selections have propagated.
        for (array, slot, source) in self.rest_arguments {
            let key = [Some(slot.to_string())];
            if self
                .writes
                .get(&array)
                .is_some_and(|paths| paths.iter().any(|path| matches_path(path, &key)))
            {
                written.insert(source);
            }
        }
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
                            if suffix.is_empty() && !self.rest.contains(param) {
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
                inner if inner.as_member_expression().is_some() => {
                    for (prefix, root) in self.member_paths(inner) {
                        for (actual, source) in
                            self.helpers.fields.objects.get(&root).into_iter().flatten()
                        {
                            if actual.len() < prefix.len()
                                || !matches_path(&prefix, &actual[..prefix.len()])
                            {
                                continue;
                            }
                            let suffix = &actual[prefix.len()..];
                            if !copy || !suffix.is_empty() {
                                let mut nested = path.clone();
                                nested.extend_from_slice(suffix);
                                fields.push((nested, *source));
                            }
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
