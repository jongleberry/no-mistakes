//! Python decides a function's locals before executing its first statement.
//! Loop back edges need the same writes, including global and nonlocal ones.
use super::{names, Scope};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Alias, Comprehension, ExceptHandler, Expr, ExprContext, Pattern, Stmt};
use ruff_text_size::Ranged;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Writes<'a> {
    bound: BTreeSet<&'a str>,
    repeated: BTreeSet<&'a str>,
    globals: BTreeSet<&'a str>,
    nonlocals: BTreeSet<&'a str>,
    mutations: Vec<&'a Expr>,
    nested: bool,
    guard: Option<u32>,
    imports: Scope,
    ends: BTreeMap<&'a str, u32>,
}

impl<'a> Writes<'a> {
    pub(super) fn collect(body: &'a [Stmt]) -> Self {
        let mut writes = Self::default();
        writes.visit_body(body);
        for target in &writes.mutations {
            names::hide_target(&mut writes.imports, target);
        }
        writes.imports.retain(|name, _| {
            !writes.repeated.contains(name.as_str()) && !writes.bound.contains("*")
        });
        writes
    }

    fn bind(&mut self, name: &'a str) {
        if !self.bound.insert(name) {
            self.repeated.insert(name);
        }
    }

    pub(super) fn exclude_locals(&self, local: &mut Scope, module: &Scope) {
        local.retain(|name, _| {
            !self.bound.contains(name.as_str()) || self.nonlocals.contains(name.as_str())
        });
        for &name in &self.globals {
            local.remove(name);
            if let Some(&proof) = module.get(name) {
                local.insert(name.to_owned(), proof);
            }
        }
    }

    // An enclosing function can replace a module binding before a nested
    // global reads it. An ordinary local shadow leaves the module untouched.
    pub(super) fn nested_globals(&self, module: &mut Scope) {
        for name in self.globals.intersection(&self.bound) {
            module.remove(*name);
        }
    }

    pub(super) fn exclude_writes(&self, names: &mut Scope) {
        for target in &self.mutations {
            // Only changes to the executor chain affect an earlier iteration.
            // Connection settings such as autocommit leave the receiver intact.
            let Expr::Attribute(attr) = target else {
                continue;
            };
            if matches!(
                attr.attr.as_str(),
                "execute"
                    | "executemany"
                    | "cursor"
                    | "connect"
                    | "connection"
                    | "db"
                    | "transaction"
            ) {
                let mut owner = attr.value.as_ref();
                while let Expr::Attribute(parent) = owner {
                    owner = &parent.value;
                }
                if let Expr::Name(name) = owner {
                    names.remove(name.id.as_str());
                }
            }
        }
        names.retain(|name, _| !self.bound.contains(name.as_str()));
    }

    // A missing path can leave an import unbound. It cannot supply another
    // driver when this is the only binding. Inside the guard, require the
    // function's own defining path to have seen that exact import.
    pub(super) fn inherit(
        &self,
        local: &mut Scope,
        final_names: &Scope,
        module_position: Option<u32>,
    ) {
        local.retain(|name, proof| {
            final_names.get(name) == Some(proof) || self.imports.get(name) == Some(proof)
        });
        if let Some(at) = module_position {
            for (name, &proof) in &self.imports {
                if self.ends.get(name.as_str()).is_some_and(|&end| end <= at) {
                    local.insert(name.clone(), proof);
                }
            }
        }
    }
}

impl<'a> Visitor<'a> for Writes<'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        let previous = self.guard;
        match stmt {
            Stmt::FunctionDef(def) => self.bind(def.name.as_str()),
            Stmt::ClassDef(def) => self.bind(def.name.as_str()),
            Stmt::Global(node) => self.globals.extend(node.names.iter().map(|id| id.as_str())),
            Stmt::Nonlocal(node) => self
                .nonlocals
                .extend(node.names.iter().map(|id| id.as_str())),
            Stmt::If(_) | Stmt::Try(_) if self.guard.is_none() => {
                self.guard = Some(stmt.end().to_u32());
            }
            Stmt::Import(_) | Stmt::ImportFrom(_) if self.guard.is_some() => {
                names::import_statement(&mut self.imports, stmt);
            }
            _ => {}
        }
        // Decorators, defaults and bases are evaluated in the enclosing scope.
        self.nested = matches!(stmt, Stmt::FunctionDef(_) | Stmt::ClassDef(_));
        visitor::walk_stmt(self, stmt);
        self.nested = false;
        self.guard = previous;
    }

    fn visit_body(&mut self, body: &'a [Stmt]) {
        if !self.nested {
            visitor::walk_body(self, body);
        }
    }

    fn visit_alias(&mut self, alias: &'a Alias) {
        let name = names::alias_name(alias);
        self.bind(name);
        if let Some(end) = self.guard {
            self.ends.insert(name, end);
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Name(name) if matches!(name.ctx, ExprContext::Store | ExprContext::Del) => {
                self.bind(name.id.as_str());
            }
            Expr::Attribute(node) if !node.ctx.is_load() => {
                self.mutations.push(expr);
                visitor::walk_expr(self, expr);
            }
            Expr::Subscript(node) if !node.ctx.is_load() => {
                self.mutations.push(expr);
                visitor::walk_expr(self, expr);
            }
            Expr::Lambda(lambda) => {
                if let Some(parameters) = &lambda.parameters {
                    self.visit_parameters(parameters);
                }
            }
            _ => visitor::walk_expr(self, expr),
        }
    }

    fn visit_comprehension(&mut self, generator: &'a Comprehension) {
        // The iteration target is local to the comprehension. A walrus in
        // the iterable, filters or result still binds in the enclosing scope.
        self.visit_expr(&generator.iter);
        for test in &generator.ifs {
            self.visit_expr(test);
        }
    }

    fn visit_except_handler(&mut self, handler: &'a ExceptHandler) {
        let ExceptHandler::ExceptHandler(node) = handler;
        if let Some(name) = &node.name {
            self.bind(name.as_str());
        }
        visitor::walk_except_handler(self, handler);
    }

    fn visit_pattern(&mut self, pattern: &'a Pattern) {
        if let Some(name) = pattern.capture_name() {
            self.bind(name.as_str());
        }
        visitor::walk_pattern(self, pattern);
    }
}
