use super::{
    BindingPattern, Expression, Fields, HashMap, HashSet, Path, Selected, SymbolId, Visitor,
};

impl Visitor<'_> {
    pub(in super::super) fn member_paths(&self, value: &Expression<'_>) -> Selected {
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
        for (suffix, alias) in self.helpers.fields.bindings(pattern) {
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
    pub(super) fn bindings(&mut self, pattern: &BindingPattern<'_>) -> Selected {
        let mut bindings = Vec::new();
        let mut pending = vec![(pattern, Path::new())];
        while let Some((pattern, path)) = pending.pop() {
            match pattern {
                BindingPattern::BindingIdentifier(binding) => {
                    if let Some(symbol) = binding.symbol_id.get() {
                        bindings.push((path, symbol));
                    }
                }
                BindingPattern::AssignmentPattern(default) => pending.push((&default.left, path)),
                BindingPattern::ObjectPattern(fields) => {
                    if let Some(rest) = &fields.rest {
                        // Rest copies the container but retains nested references.
                        if let BindingPattern::BindingIdentifier(id) = &rest.argument {
                            self.rest.extend(id.symbol_id.get());
                        }
                        pending.push((&rest.argument, path.clone()));
                    }
                    for field in &fields.properties {
                        let mut nested = path.clone();
                        nested.push(
                            crate::ast::property_key_name(&field.key).map(|key| key.into_owned()),
                        );
                        pending.push((&field.value, nested));
                    }
                }
                BindingPattern::ArrayPattern(fields) => {
                    if let Some(rest) = &fields.rest {
                        if let BindingPattern::BindingIdentifier(id) = &rest.argument {
                            if let Some(symbol) = id.symbol_id.get() {
                                self.rest.insert(symbol);
                                self.offsets.insert(symbol, fields.elements.len());
                                bindings.push((path.clone(), symbol));
                            }
                        }
                    }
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
        bindings
    }

    /// Follow writes backwards through both whole-object aliases and
    /// selections, retaining the suffix when an alias points into a field.
    pub(super) fn propagate(
        &mut self,
        aliases: &HashMap<SymbolId, Vec<SymbolId>>,
        written: &mut HashSet<SymbolId>,
    ) {
        let mut pending: Selected = written.iter().map(|id| (Path::new(), *id)).collect();
        for (id, paths) in self.writes.drain() {
            pending.extend(paths.into_iter().map(|path| (path, id)));
        }
        // Self-selections can double the number of paths at each depth.
        // Budget each symbol separately so traversal order cannot exhaust
        // the budget of an unrelated fixture.
        let mut seen = HashMap::<_, HashSet<Path>>::new();
        while let Some((path, id)) = pending.pop() {
            let paths = seen.entry(id).or_default();
            if paths.len() >= 4096 {
                written.insert(id);
                continue;
            }
            if !paths.insert(path.clone()) {
                continue;
            }
            // Translate the first selection back to the original array,
            // counting holes as well as bound elements before the rest.
            let mut path = path;
            if let (Some(offset), Some(Some(key))) = (self.offsets.get(&id), path.first_mut()) {
                let Some(index) = key
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| i.checked_add(*offset))
                else {
                    continue;
                };
                *key = index.to_string();
            }
            if !path.is_empty() {
                self.writes.entry(id).or_default().push(path.clone());
            }
            if let Some(parents) = aliases.get(&id) {
                pending.extend(parents.iter().map(|parent| (path.clone(), *parent)));
            }
            if path.is_empty() && self.rest.contains(&id) {
                continue;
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
