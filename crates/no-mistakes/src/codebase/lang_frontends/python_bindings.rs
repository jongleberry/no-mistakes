//! Keep local imports and shadowing inside the scope that binds them.
use super::super::imports::{prefix_package, resolve_relative};
use super::Names;
use ruff_python_ast::visitor::{walk_stmt, Visitor};
use ruff_text_size::Ranged;
include!("python_celery.rs");
include!("python_expressions.rs");
include!("python_globals.rs");
include!("python_branches.rs");
include!("python_try.rs");
include!("python_loops.rs");
use ruff_python_ast::{Expr, ModModule, Stmt, StmtImportFrom};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
#[derive(Default)]
struct Scope {
    factories: BTreeSet<String>,
    fastapi_locals: BTreeMap<String, String>,
    guards: BTreeMap<String, Vec<super::StarGuard>>,
    modules: BTreeMap<String, Option<String>>,
    global_writes: BTreeMap<String, Option<String>>,
    uncertain_globals: std::collections::BTreeSet<String>,
    global_imports: BTreeMap<String, (String, String)>,
    globals: std::collections::BTreeSet<String>,
    returns: Vec<Branch>,
    lambda: bool,
    executing: bool,
    deferred_body: bool,
    class: bool,
    comprehension: bool,
}

struct Reader<'a> {
    file: Names,
    route_strings: BTreeMap<String, String>,
    patch_params: BTreeSet<u32>,
    postponed: bool,
    annotation: bool,
    definitions: BTreeMap<usize, &'a ruff_python_ast::StmtFunctionDef>,
    called: BTreeSet<usize>,
    possible: BTreeMap<String, BTreeSet<usize>>,
    effects: BTreeMap<usize, CallEffects>,
    has_globals: bool,
    remaining_calls: usize,
    active_calls: std::collections::BTreeSet<usize>,
    call_names: Vec<String>,
    deferred: Vec<Deferred<'a>>,
    exits: Vec<Exits<'a>>,
    scopes: Vec<Scope>,
    path: &'a Path,
    package: Option<&'a str>,
    root: Option<&'a Path>,
}

include!("python_reader.rs");
include!("python_django_reader.rs");
include!("python_patch_bindings.rs");
include!("python_from.rs");
include!("python_targets.rs");

impl<'a> Reader<'a> {
    fn annotated_assignment(&mut self, stmt: &'a Stmt, assign: &'a ruff_python_ast::StmtAnnAssign) {
        let class = self.scopes.last().is_some_and(|scope| scope.class);
        if assign.value.is_none() && (self.scopes.len() == 1 || class) {
            self.visit_annotation(&assign.annotation);
            if !matches!(&*assign.target, Expr::Name(_)) {
                self.visit_expr(&assign.target);
            }
        } else if self.scopes.len() > 1 && !class {
            if let Some(value) = &assign.value {
                self.visit_expr(value);
            }
            let previous = std::mem::replace(&mut self.annotation, true);
            self.visit_annotation(&assign.annotation);
            self.annotation = previous;
            self.visit_expr(&assign.target);
        } else {
            walk_stmt(self, stmt);
        }
    }
}

impl<'a> Visitor<'a> for Reader<'a> {
    fn visit_with_item(&mut self, item: &'a ruff_python_ast::WithItem) {
        // Evaluate the receiver before the as-target can shadow it.
        let context = self.context_binding(item);
        ruff_python_ast::visitor::walk_with_item(self, item);
        if let Some((name, marker, guards)) = context {
            self.bind_marker(name, &marker, &guards);
        }
    }

    fn visit_body(&mut self, body: &'a [Stmt]) {
        self.statements(body);
    }

    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        self.django_assignment(stmt);
        if self.writes_exports() {
            self.file.exports.statement(stmt);
        }
        let marked = self.marked_targets(stmt);
        let writes = match stmt {
            Stmt::Assign(a) => a.targets.as_slice(),
            Stmt::AnnAssign(a) if a.value.is_some() => std::slice::from_ref(a.target.as_ref()),
            _ => &[],
        };
        let attributes = writes
            .iter()
            .filter_map(|target| {
                let Expr::Attribute(attr) = target else {
                    return None;
                };
                let base = self.patch_qualified(&attr.value)?;
                Self::patch_parameter(&base).then(|| format!("{base}.{}", attr.attr))
            })
            .collect::<Vec<_>>();
        self.receiver_value(stmt, &attributes, marked.as_ref());
        match stmt {
            Stmt::Return(_) => {
                walk_stmt(self, stmt);
                self.record_return();
            }
            Stmt::Try(block) => self.try_block(block),
            Stmt::Match(block) => self.match_block(block),
            Stmt::If(branch) => self.conditional(branch),
            Stmt::Global(global) => self.global(global),
            Stmt::ClassDef(class) => self.class(class),
            Stmt::FunctionDef(function) => self.function(function),
            Stmt::For(block) => self.for_loop(block),
            Stmt::While(block) => self.while_loop(block),
            Stmt::AnnAssign(assign) => self.annotated_assignment(stmt, assign),
            Stmt::Import(import) => self.plain_import(import),
            Stmt::AugAssign(assign) => {
                // Ruff marks the target as a store, but the old value is read before the RHS.
                if let Expr::Attribute(attr) = assign.target.as_ref() {
                    self.attribute(attr);
                }
                walk_stmt(self, stmt);
            }
            Stmt::ImportFrom(import) => self.from(import),
            _ => walk_stmt(self, stmt),
        }
        for key in attributes {
            self.bind(&key, marked.as_ref().map(|(_, value, _)| value.clone()));
        }
        if let Some((targets, marker, guards)) = marked {
            for target in targets {
                if let Expr::Name(name) = target {
                    self.bind_marker(name.id.as_str(), &marker, &guards);
                }
            }
        }
    }

    fn visit_except_handler(&mut self, handler: &'a ruff_python_ast::ExceptHandler) {
        self.handler(handler);
    }

    fn visit_pattern(&mut self, pattern: &'a ruff_python_ast::Pattern) {
        self.pattern(pattern);
    }

    fn visit_annotation(&mut self, expr: &'a Expr) {
        let previous = self.annotation;
        self.annotation |= self.postponed;
        self.visit_expr(expr);
        self.annotation = previous;
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        self.expression(expr);
    }
}

/// Names bound only by one unconditional, simple module assignment.
/// Visit its value for nested writes and count every other binding against it.
pub(in crate::codebase::lang_frontends) fn single_assignments(body: &[Stmt]) -> BTreeSet<&str> {
    let mut candidates = BTreeSet::new();
    let mut effects = BodyEffects {
        class: true, // Module annotations, like class annotations, can execute.
        ..Default::default()
    };
    for stmt in body {
        if let Stmt::Assign(assign) = stmt {
            if let [Expr::Name(name)] = assign.targets.as_slice() {
                if candidates.insert(name.id.as_str()) {
                    effects.visit_expr(&assign.value);
                    continue;
                }
            }
        }
        effects.visit_stmt(stmt);
    }
    candidates.retain(|name| !effects.writes.contains(*name));
    candidates
}
