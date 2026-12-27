// Only bindings common to all paths can be used to prove a reference.
// Keep the uses and imports collected on every reachable path for test plans.
#[derive(Clone)]
struct Branch {
    factories: BTreeSet<String>,
    global_writes: BTreeMap<String, Option<String>>,
    global_imports: BTreeMap<String, (String, String)>,
    uncertain_globals: std::collections::BTreeSet<String>,
    guards: BTreeMap<String, Vec<super::StarGuard>>,
    modules: BTreeMap<String, Option<String>>,
    exports: super::exports::Exports,
    bindings: BTreeMap<String, (String, String)>,
    functions: BTreeMap<String, usize>,
    possible: BTreeMap<String, BTreeSet<usize>>,
    declared: std::collections::BTreeSet<String>,
    bound: BTreeMap<String, usize>,
    stars: Vec<String>,
}

impl Branch {
    fn save(reader: &Reader<'_>) -> Self {
        let file = &reader.file;
        let scope = reader.scopes.last().expect("module scope");
        Self {
            factories: scope.factories.clone(),
            global_writes: scope.global_writes.clone(),
            global_imports: scope.global_imports.clone(),
            uncertain_globals: scope.uncertain_globals.clone(),
            guards: scope.guards.clone(),
            modules: scope.modules.clone(),
            exports: file.exports.clone(),
            bindings: file.bindings.clone(),
            functions: file.functions.clone(),
            possible: reader.possible.clone(),
            declared: file.declared.clone(),
            bound: file.bound.clone(),
            stars: file.stars.clone(),
        }
    }

    fn restore(self, reader: &mut Reader<'_>) {
        let scope = reader.scopes.last_mut().expect("module scope");
        scope.factories = self.factories;
        scope.guards = self.guards;
        scope.modules = self.modules;
        scope.global_writes = self.global_writes;
        scope.global_imports = self.global_imports;
        scope.uncertain_globals = self.uncertain_globals;
        let file = &mut reader.file;
        file.exports = self.exports;
        file.bindings = self.bindings;
        file.functions = self.functions;
        reader.possible = self.possible;
        file.declared = self.declared;
        file.bound = self.bound;
        file.stars = self.stars;
    }

    fn merge(&mut self, other: Self, reader: &mut Reader<'_>) {
        self.factories.retain(|name| other.factories.contains(name));
        if self.exports != other.exports {
            self.exports = super::exports::Exports::Unknown;
        }
        // Either path can supply a real use. An unguarded path suffices.
        self.guards.retain(|key, paths| {
            let Some(right) = other.guards.get(key) else {
                return false;
            };
            paths.extend_from_slice(right);
            paths.sort();
            paths.dedup();
            true
        });
        let different_stars = self.stars != other.stars;
        if different_stars {
            self.stars.truncate(
                self.stars
                    .iter()
                    .zip(&other.stars)
                    .take_while(|(a, b)| a == b)
                    .count(),
            );
            reader.file.uncertain.insert("*".into());
        }
        let globals: std::collections::BTreeSet<_> = self
            .global_writes
            .keys()
            .chain(other.global_writes.keys())
            .cloned()
            .collect();
        for key in globals {
            let left = self.global(&key, reader);
            let right = other.global(&key, reader);
            if left != right {
                if left.ambiguous_provider(&right) {
                    self.uncertain_globals.insert(key.clone());
                }
                self.global_imports.remove(&key);
                self.global_writes.insert(key, None);
            }
        }
        self.uncertain_globals.extend(other.uncertain_globals);
        // Direct calls need agreement. A deferred revisit needs just one surviving path.
        for (name, positions) in other.possible {
            self.possible.entry(name).or_default().extend(positions);
        }
        let keys: std::collections::BTreeSet<_> = self
            .modules
            .keys()
            .chain(other.modules.keys())
            .cloned()
            .collect();
        for key in keys {
            let left = self.modules.get(&key);
            let right = other.modules.get(&key);
            if !different_stars
                && left == right
                && self.functions.get(&key) == other.functions.get(&key)
                && self.bound.get(&key) == other.bound.get(&key)
                && self.bindings.get(&key) == other.bindings.get(&key)
                && self.declared.contains(&key) == other.declared.contains(&key)
            {
                continue;
            }
            if !different_stars
                && reader.scopes.len() == 1
                && [left, right]
                    .into_iter()
                    .flatten()
                    .any(|value| provider(value.as_ref()).is_some())
            {
                reader.file.uncertain.insert(key.clone());
            }
            self.modules.insert(key.clone(), None);
            if reader.scopes.len() == 1 {
                self.bindings.remove(&key);
                for position in self
                    .functions
                    .remove(&key)
                    .into_iter()
                    .chain(other.functions.get(&key).copied())
                {
                    self.possible
                        .entry(key.clone())
                        .or_default()
                        .insert(position);
                }
                self.declared.remove(&key);
                self.bound.insert(key, self.stars.len());
            }
        }
    }
}

impl<'a> Reader<'a> {
    fn record_return(&mut self) {
        if self.scopes.last().is_some_and(|scope| scope.executing) {
            let exit = Branch::save(self);
            let scope = self.scopes.last_mut().expect("function scope");
            scope.returns.push(exit);
        }
    }

    fn conditional(&mut self, stmt: &'a ruff_python_ast::StmtIf) {
        let first = (Some(&*stmt.test), stmt.body.as_slice());
        let clauses = stmt
            .elif_else_clauses
            .iter()
            .map(|arm| (arm.test.as_ref(), arm.body.as_slice()));
        let mut merged: Option<Branch> = None;
        for (condition, body) in std::iter::once(first)
            .chain(clauses)
            .chain([(None, &[][..])])
        {
            if let Some(test) = condition {
                self.visit_expr(test);
                if matches!(test, Expr::BooleanLiteral(flag) if !flag.value) {
                    continue;
                }
            }
            if condition.is_none() || matches!(condition, Some(Expr::BooleanLiteral(_))) {
                self.visit_body(body);
                if let Some(mut state) = merged {
                    state.merge(Branch::save(self), self);
                    state.restore(self);
                }
                return;
            }
            let initial = Branch::save(self);
            self.visit_body(body);
            let arm = Branch::save(self);
            match &mut merged {
                Some(state) => state.merge(arm, self),
                None => merged = Some(arm),
            }
            initial.restore(self);
        }
    }
}
