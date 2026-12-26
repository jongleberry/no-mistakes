pub(super) fn unwrap_call_start(mut expr: &Expression<'_>) -> Option<u32> {
    for _ in 0..8 {
        match expr {
            Expression::AwaitExpression(a) => expr = &a.argument,
            Expression::ParenthesizedExpression(p) => expr = &p.expression,
            Expression::TSAsExpression(a) => expr = &a.expression,
            Expression::TSSatisfiesExpression(s) => expr = &s.expression,
            Expression::TSNonNullExpression(n) => expr = &n.expression,
            Expression::ChainExpression(c) => match &c.expression {
                oxc_ast::ast::ChainElement::CallExpression(call) => return Some(call.span.start),
                _ => return None,
            },
            Expression::CallExpression(call) => return Some(call.span.start),
            _ => return None,
        }
    }
    None
}

/// The value a declaration keeps. A write from another function is out of
/// sight here, so an absent start value proves nothing about later reads.
pub(super) fn declared_value(
    clients: &super::local_clients::LocalClientIndex,
    binding: u32,
    value: StaticExpr,
) -> StaticExpr {
    if !clients.is_captured_mutated(binding) {
        return value;
    }
    maybe_written(value)
}

fn maybe_written(value: StaticExpr) -> StaticExpr {
    match value {
        StaticExpr::Undefined => StaticExpr::WrittenElsewhere,
        StaticExpr::Null => StaticExpr::Dynamic,
        value => value,
    }
}

fn is_absent(value: &StaticExpr) -> bool {
    matches!(value, StaticExpr::Undefined | StaticExpr::Null)
}

fn absent_keys<'e>(entries: &'e [ObjectEntry], keys: &mut Vec<&'e str>) {
    for entry in entries {
        match entry {
            ObjectEntry::Prop(key, value) if is_absent(value) => keys.push(key),
            ObjectEntry::Choice(paths) => paths.iter().for_each(|path| absent_keys(path, keys)),
            _ => {}
        }
    }
}

fn forget_keys(entries: &mut [ObjectEntry], keys: &[String]) {
    for entry in entries {
        match entry {
            ObjectEntry::Prop(key, value) if is_absent(value) && keys.contains(key) => {
                *value = maybe_written(value.clone());
            }
            ObjectEntry::Choice(paths) => {
                paths.iter_mut().for_each(|path| forget_keys(path, keys));
            }
            _ => {}
        }
    }
}

impl TsCollector<'_> {
    /// A deferred function that starts at `start` may run after its owner sets a
    /// name or a member again, so an absent value from before the function proves
    /// nothing inside it.
    pub(super) fn forget_absent_values_set_after(&mut self, start: u32) {
        let mut names: Vec<String> = Vec::new();
        for (name, value) in &self.consts {
            let binding = is_absent(value).then(|| self.lookup_client_slot(name).binding);
            if (binding.flatten()).is_some_and(|binding| !self.local_clients.stays_absent(binding))
            {
                names.push(name.clone());
            }
        }
        for name in names {
            if let Some(value) = self.consts.get_mut(&name) {
                *value = maybe_written(value.clone());
            }
        }
        self.forget_absent_members(|at| at >= start);
    }

    /// The next round of a loop sees a member that this round sets.
    pub(super) fn forget_absent_members_set_in(&mut self, span: Span) {
        self.forget_absent_members(|at| span.start <= at && at < span.end);
    }

    fn forget_absent_members(&mut self, seen: impl Fn(u32) -> bool) {
        let writes = &self.local_clients.value_writes;
        if writes.is_empty() {
            return;
        }
        let mut forgotten = Vec::new();
        for (name, value) in &self.consts {
            let StaticExpr::Object { entries, .. } = value else {
                continue;
            };
            let Some(binding) = self.lookup_client_slot(name).binding else {
                continue;
            };
            let mut keys = Vec::new();
            absent_keys(entries, &mut keys);
            keys.retain(|key| writes.sets_member(binding, key, |write| seen(write.at)));
            if !keys.is_empty() {
                let keys: Vec<String> = keys.into_iter().map(str::to_owned).collect();
                forgotten.push((name.clone(), keys));
            }
        }
        for (name, keys) in forgotten {
            if let Some(StaticExpr::Object { entries, .. }) = self.consts.get_mut(&name) {
                forget_keys(entries, &keys);
            }
        }
    }

    pub(super) fn match_paginator_call(
        &self,
        call: &oxc_ast::ast::CallExpression<'_>,
    ) -> Option<DynamoOpKind> {
        match &call.callee {
            Expression::Identifier(id) => self.imports.resolve_paginator_name(id.name.as_str()),
            Expression::StaticMemberExpression(m) => {
                let Expression::Identifier(ns) = &m.object else {
                    return None;
                };
                self.imports
                    .namespaces
                    .contains(ns.name.as_str())
                    .then(|| map_paginator_symbol(m.property.name.as_str()))?
            }
            _ => None,
        }
    }
}
