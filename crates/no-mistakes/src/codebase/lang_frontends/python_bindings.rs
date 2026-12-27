//! Keep local imports and shadowing inside the scope that binds them.
use super::super::imports::{prefix_package, resolve_relative};
use super::Names;
use ruff_python_ast::visitor::{walk_stmt, Visitor};
use ruff_text_size::Ranged;
include!("python_celery.rs");
include!("python_expressions.rs");
include!("python_branches.rs");
include!("python_loops.rs");
use ruff_python_ast::{Expr, ModModule, Stmt, StmtImportFrom};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Default)]
struct Scope {
    fixture: Option<u32>,
    guards: BTreeMap<String, Vec<super::StarGuard>>,
    // None hides an outer import.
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
    monkeypatch: BTreeSet<u32>,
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

impl Names {
    pub(in super::super) fn read(
        tree: &ModModule,
        path: &Path,
        package: Option<&str>,
        root: Option<&Path>,
        source: &str,
        monkeypatch: BTreeSet<u32>,
    ) -> Self {
        let mut reader = Reader {
            monkeypatch,
            file: Self {
                newlines: memchr::memchr_iter(b'\n', source.as_bytes()).collect(),
                ..Self::default()
            },
            postponed: false,
            annotation: false,
            definitions: BTreeMap::new(),
            called: BTreeSet::new(),
            possible: BTreeMap::new(),
            effects: BTreeMap::new(),
            has_globals: source.contains("global") && has_globals(tree),
            remaining_calls: source.len(),
            active_calls: Default::default(),
            call_names: Vec::new(),
            deferred: Vec::new(),
            exits: Vec::new(),
            scopes: vec![Scope::default()],
            path,
            package,
            root,
        };
        reader.visit_body(&tree.body);
        reader.finish_scope();
        let module = reader.scopes.pop().expect("module scope");
        reader.file.alias_guards = module.guards;
        reader.file.aliases = module
            .modules
            .into_iter()
            .filter_map(|(name, module)| Some((name, module?)))
            .collect();
        reader.file.newlines = Vec::new();
        reader.file
    }
}

include!("python_from.rs");
include!("python_targets.rs");

impl<'a> Visitor<'a> for Reader<'a> {
    fn visit_body(&mut self, body: &'a [Stmt]) {
        self.statements(body);
    }

    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if self.writes_exports() {
            self.file.exports.statement(stmt);
        }
        let marked = self.marked_targets(stmt);
        match stmt {
            Stmt::Return(_) => {
                walk_stmt(self, stmt);
                if self.scopes.last().is_some_and(|scope| scope.executing) {
                    let exit = Branch::save(self);
                    self.scopes
                        .last_mut()
                        .expect("function scope")
                        .returns
                        .push(exit);
                }
            }
            Stmt::Try(block) => self.try_block(block),
            Stmt::Match(block) => self.match_block(block),
            Stmt::If(branch) => self.conditional(branch),
            Stmt::Global(global) => self.global(global),
            Stmt::ClassDef(class) => self.class(class),
            Stmt::FunctionDef(function) => self.function(function),
            Stmt::For(block) => self.for_loop(block),
            Stmt::While(block) => self.while_loop(block),
            Stmt::AnnAssign(assign)
                if assign.value.is_none()
                    && (self.scopes.len() == 1
                        || self.scopes.last().is_some_and(|scope| scope.class)) =>
            {
                self.visit_annotation(&assign.annotation);
                if !matches!(&*assign.target, Expr::Name(_)) {
                    self.visit_expr(&assign.target);
                }
            }
            Stmt::AnnAssign(assign)
                if self.scopes.len() > 1 && !self.scopes.last().is_some_and(|s| s.class) =>
            {
                if let Some(value) = &assign.value {
                    self.visit_expr(value);
                }
                let previous = std::mem::replace(&mut self.annotation, true);
                self.visit_annotation(&assign.annotation);
                self.annotation = previous;
                self.visit_expr(&assign.target);
            }
            Stmt::Import(import) => {
                for alias in &import.names {
                    let name = alias.name.as_str();
                    let local = alias.asname.as_ref().map_or(name, |a| a.as_str());
                    self.file
                        .import(name.to_owned(), alias.asname.as_ref(), true);
                    self.bind(local, Some(name.to_owned()));
                    if alias.asname.is_none() {
                        if let Some((top, _)) = name.split_once('.') {
                            self.bind(top, Some(top.to_owned()));
                            self.file.prefixes.insert(top.to_owned());
                        }
                    }
                }
            }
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
