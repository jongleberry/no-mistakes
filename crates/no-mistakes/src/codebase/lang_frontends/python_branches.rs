// Only bindings common to all paths can be used to prove a reference.
// Keep the uses and imports collected on every reachable path for test plans.
#[derive(Clone)]
struct Branch {
    modules: BTreeMap<String, Option<String>>,
    exports: super::exports::Exports,
    bindings: BTreeMap<String, (String, String)>,
    declared: std::collections::BTreeSet<String>,
    bound: BTreeMap<String, usize>,
    stars: Vec<String>,
}

impl Branch {
    fn save(reader: &Reader<'_>) -> Self {
        let file = &reader.file;
        Self {
            modules: reader.scopes.last().expect("module scope").modules.clone(),
            exports: file.exports.clone(),
            bindings: file.bindings.clone(),
            declared: file.declared.clone(),
            bound: file.bound.clone(),
            stars: file.stars.clone(),
        }
    }

    fn restore(self, reader: &mut Reader<'_>) {
        reader.scopes.last_mut().expect("module scope").modules = self.modules;
        let file = &mut reader.file;
        file.exports = self.exports;
        file.bindings = self.bindings;
        file.declared = self.declared;
        file.bound = self.bound;
        file.stars = self.stars;
    }

    fn merge(&mut self, other: Self, reader: &mut Reader<'_>) {
        if self.exports != other.exports {
            self.exports = super::exports::Exports::Unknown;
        }
        if self.stars != other.stars {
            self.stars.truncate(
                self.stars
                    .iter()
                    .zip(&other.stars)
                    .take_while(|(a, b)| a == b)
                    .count(),
            );
            reader.file.uncertain.insert("*".into());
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
            if left == right
                && self.bindings.get(&key) == other.bindings.get(&key)
                && self.declared.contains(&key) == other.declared.contains(&key)
            {
                continue;
            }
            if reader.scopes.len() == 1
                && (left.is_some_and(Option::is_some) || right.is_some_and(Option::is_some))
            {
                reader.file.uncertain.insert(key.clone());
            }
            self.modules.insert(key.clone(), None);
            if reader.scopes.len() == 1 {
                self.bindings.remove(&key);
                self.declared.remove(&key);
                self.bound.insert(key, self.stars.len());
            }
        }
    }
}

impl<'a> Reader<'a> {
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

    fn global(&mut self, stmt: &ruff_python_ast::StmtGlobal) {
        if self.scopes.len() > 1 {
            for name in &stmt.names {
                let module = self.scopes[0].modules.get(name.as_str()).cloned().flatten();
                self.bind(name.as_str(), module);
            }
        }
    }
}

impl Names {
    fn prefixes(&self) -> impl Iterator<Item = String> + '_ {
        self.prefixes
            .iter()
            .filter(|prefix| self.lines.keys().any(|(module, _)| module == *prefix))
            .cloned()
    }

    // Use the same reachable statements for import and reference edges.
    fn import(
        &mut self,
        module: String,
        alias: Option<&ruff_python_ast::Identifier>,
        absolute: bool,
    ) {
        if absolute {
            self.absolute.insert(module.clone());
        }
        if let Some(alias) = alias {
            self.imports.insert(format!("{alias}={module}"));
        }
        self.imports.insert(module);
    }

    pub(in super::super) fn imports(&mut self) -> (Vec<String>, Vec<String>) {
        let mut imports = std::mem::take(&mut self.imports);
        imports.extend(self.prefixes());
        (
            imports.into_iter().collect(),
            std::mem::take(&mut self.absolute).into_iter().collect(),
        )
    }
}

impl<'a> Reader<'a> {
    fn try_block(&mut self, block: &'a ruff_python_ast::StmtTry) {
        // A handler may start after any completed statement, before a
        // subsequent assignment restores the original binding.
        let mut initial = Branch::save(self);
        for stmt in &block.body {
            self.visit_stmt(stmt);
            if !block.handlers.is_empty() {
                initial.merge(Branch::save(self), self);
            }
            if matches!(
                stmt,
                Stmt::Raise(_) | Stmt::Return(_) | Stmt::Break(_) | Stmt::Continue(_)
            ) {
                break;
            }
        }
        self.visit_body(&block.orelse);
        let mut joined = Branch::save(self);
        for handler in &block.handlers {
            initial.clone().restore(self);
            self.visit_except_handler(handler);
            joined.merge(Branch::save(self), self);
        }
        joined.restore(self);
        self.visit_body(&block.finalbody);
    }
    fn match_block(&mut self, block: &'a ruff_python_ast::StmtMatch) {
        self.visit_expr(&block.subject);
        let initial = Branch::save(self);
        let mut joined = initial.clone();
        for case in &block.cases {
            initial.clone().restore(self);
            self.visit_match_case(case);
            joined.merge(Branch::save(self), self);
        }
        joined.restore(self);
    }
}
