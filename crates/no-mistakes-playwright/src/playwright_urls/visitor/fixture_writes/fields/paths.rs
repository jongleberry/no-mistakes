use super::{Expression, Fields, HashMap, HashSet, Path, Selected, SymbolId, Visitor};

impl Visitor<'_> {
    pub(super) fn member_paths(&self, value: &Expression<'_>) -> Selected {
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
            return Vec::new();
        }
        path.reverse();
        self.sources(inner)
            .into_iter()
            .map(|root| (path.clone(), root))
            .collect()
    }

    pub(in super::super) fn alias_pattern(
        &mut self,
        pattern: &super::BindingPattern<'_>,
        init: &Expression<'_>,
    ) {
        let mut sources = self.member_paths(init);
        sources.extend(
            self.sources(init)
                .into_iter()
                .map(|root| (Path::new(), root)),
        );
        for (suffix, alias) in Fields::bindings(pattern) {
            for (prefix, root) in &sources {
                let mut path = prefix.clone();
                path.extend_from_slice(&suffix);
                self.helpers
                    .fields
                    .paths
                    .entry(alias)
                    .or_default()
                    .push((path, *root));
            }
        }
    }

    pub(in super::super) fn alias_path(&mut self, alias: SymbolId, value: &Expression<'_>) {
        let paths = self.member_paths(value);
        if !paths.is_empty() {
            self.helpers
                .fields
                .paths
                .entry(alias)
                .or_default()
                .extend(paths);
        }
    }

    pub(in super::super) fn record_member_path(&mut self, value: &Expression<'_>) {
        for (path, root) in self.member_paths(value) {
            self.helpers
                .fields
                .writes
                .entry(root)
                .or_default()
                .push(path);
        }
    }
}

impl Fields {
    /// Follow writes backwards through both whole-object aliases and
    /// selections, retaining the suffix when an alias points into a field.
    pub(super) fn propagate(
        &mut self,
        aliases: &HashMap<SymbolId, Vec<SymbolId>>,
        written: &HashSet<SymbolId>,
    ) {
        let mut pending: Selected = written.iter().map(|id| (Path::new(), *id)).collect();
        for (id, paths) in &self.writes {
            pending.extend(paths.iter().map(|path| (path.clone(), *id)));
        }
        let mut seen = HashSet::new();
        while let Some((path, id)) = pending.pop() {
            if !seen.insert((id, path.clone())) {
                continue;
            }
            if !path.is_empty() {
                self.writes.entry(id).or_default().push(path.clone());
            }
            if let Some(parents) = aliases.get(&id) {
                pending.extend(parents.iter().map(|parent| (path.clone(), *parent)));
            }
            if let Some(parents) = self.paths.get(&id) {
                for (prefix, parent) in parents {
                    if prefix.len() + path.len() <= 32 {
                        let mut full = prefix.clone();
                        full.extend_from_slice(&path);
                        pending.push((full, *parent));
                    }
                }
            }
        }
    }
}
