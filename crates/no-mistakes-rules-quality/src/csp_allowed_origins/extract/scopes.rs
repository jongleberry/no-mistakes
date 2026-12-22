mod bindings;
mod eval;
mod imports;

use crate::csp_allowed_origins::finite::FiniteExpr;
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, FormalParameters, Program, Statement,
    VariableDeclaration, VariableDeclarationKind,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

pub(super) use bindings::{collect_direct_lexical_names, collect_hoisted_vars};

#[derive(Clone)]
pub(super) enum ScopeBinding {
    Finite(FiniteExpr),
    Unknown,
}

pub(super) enum FiniteEval {
    Finite(FiniteExpr),
    Overflow,
    Unknown,
}

pub(super) struct LexicalScopes {
    frames: Vec<HashMap<String, ScopeBinding>>,
}

impl LexicalScopes {
    pub(super) fn build_module(
        program: &Program<'_>,
        importer: &Path,
    ) -> (Self, BTreeMap<String, Vec<String>>) {
        let mut frame = HashMap::new();
        imports::collect_value_imports(program, importer, &mut frame);
        let mut seen_consts: HashSet<String> = frame.keys().cloned().collect();
        let mut names = Vec::new();
        collect_hoisted_vars(&program.body, &mut names);
        collect_direct_lexical_names(&program.body, &mut names);
        for name in names {
            frame.insert(name, ScopeBinding::Unknown);
        }
        let mut scopes = Self {
            frames: vec![frame],
        };
        for stmt in &program.body {
            match stmt {
                Statement::VariableDeclaration(decl) => {
                    scopes.eval_const_decl(decl, &mut seen_consts);
                }
                Statement::ExportDeclaration(export) => {
                    if let Declaration::VariableDeclaration(decl) = &export.declaration {
                        scopes.eval_const_decl(decl, &mut seen_consts);
                    }
                }
                _ => {}
            }
        }
        let exports = imports::exported_finite_strings(&scopes, program);
        (scopes, exports)
    }

    pub(super) fn is_module_scope(&self) -> bool {
        self.frames.len() == 1
    }

    pub(super) fn push_scope(&mut self) {
        self.frames.push(HashMap::new());
    }

    pub(super) fn pop_scope(&mut self) {
        if self.frames.len() > 1 {
            self.frames.pop();
        }
    }

    pub(super) fn define_unknown(&mut self, name: &str) {
        if let Some(frame) = self.frames.last_mut() {
            frame.insert(name.to_owned(), ScopeBinding::Unknown);
        }
    }

    pub(super) fn define_unknown_pattern(&mut self, pattern: &BindingPattern<'_>) {
        bindings::for_each_binding_name(pattern, &mut |name| self.define_unknown(name));
    }

    pub(super) fn define_unknown_params(&mut self, params: &FormalParameters<'_>) {
        bindings::for_each_param_name(params, &mut |name| self.define_unknown(name));
    }

    pub(super) fn predeclare_names(&mut self, names: Vec<String>) {
        for name in names {
            self.define_unknown(&name);
        }
    }

    pub(super) fn define_const(&mut self, name: &str, init: &Expression<'_>) {
        let binding = self
            .eval_finite(init)
            .map_or(ScopeBinding::Unknown, ScopeBinding::Finite);
        if let Some(frame) = self.frames.last_mut() {
            frame.insert(name.to_owned(), binding);
        }
    }

    pub(super) fn lookup(&self, name: &str) -> Option<&FiniteExpr> {
        for frame in self.frames.iter().rev() {
            if let Some(binding) = frame.get(name) {
                return match binding {
                    ScopeBinding::Finite(expr) => Some(expr),
                    ScopeBinding::Unknown => None,
                };
            }
        }
        None
    }

    fn eval_const_decl(&mut self, decl: &VariableDeclaration<'_>, seen: &mut HashSet<String>) {
        if decl.kind != VariableDeclarationKind::Const {
            return;
        }
        for declarator in &decl.declarations {
            let BindingPattern::BindingIdentifier(id) = &declarator.id else {
                continue;
            };
            let name = id.name.as_str();
            if !seen.insert(name.to_owned()) {
                self.define_unknown(name);
                continue;
            }
            if let Some(init) = &declarator.init {
                self.define_const(name, init);
            }
        }
    }
}
