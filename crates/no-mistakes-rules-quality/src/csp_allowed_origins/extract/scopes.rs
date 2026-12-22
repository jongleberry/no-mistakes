mod bindings;
mod imports;
mod writes;

use crate::csp_allowed_origins::finite::{FiniteExpr, MAX_EVAL_DEPTH};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BinaryOperator, BindingPattern, Declaration, Expression, FormalParameters, Program, Statement,
    VariableDeclaration, VariableDeclarationKind,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

pub(super) use bindings::{collect_direct_lexical_names, collect_hoisted_vars};
pub(super) use writes::collect_unshadowed_writes;

#[derive(Clone)]
pub(super) enum ScopeBinding {
    Finite(FiniteExpr),
    Unknown,
}

struct ScopeFrame {
    bindings: HashMap<String, ScopeBinding>,
    reassigned: HashSet<String>,
}

pub(super) struct LexicalScopes {
    frames: Vec<ScopeFrame>,
}

impl LexicalScopes {
    pub(super) fn build_module(
        program: &Program<'_>,
        importer: &Path,
    ) -> (Self, BTreeMap<String, Vec<String>>) {
        let mut frame = ScopeFrame {
            bindings: HashMap::new(),
            reassigned: collect_unshadowed_writes(&program.body),
        };
        imports::collect_value_imports(program, importer, &mut frame.bindings);
        let mut seen_consts: HashSet<String> = frame.bindings.keys().cloned().collect();
        let mut names = Vec::new();
        collect_hoisted_vars(&program.body, &mut names);
        collect_direct_lexical_names(&program.body, &mut names);
        for name in names {
            frame.bindings.insert(name, ScopeBinding::Unknown);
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

    pub(super) fn push_scope(&mut self, reassigned: HashSet<String>) {
        self.frames.push(ScopeFrame {
            bindings: HashMap::new(),
            reassigned,
        });
    }

    pub(super) fn pop_scope(&mut self) {
        if self.frames.len() > 1 {
            self.frames.pop();
        }
    }

    pub(super) fn define_unknown(&mut self, name: &str) {
        if let Some(frame) = self.frames.last_mut() {
            frame
                .bindings
                .insert(name.to_owned(), ScopeBinding::Unknown);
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
        let is_reassigned = self
            .frames
            .last()
            .is_some_and(|frame| frame.reassigned.contains(name));
        if is_reassigned {
            self.define_unknown(name);
            return;
        }
        let binding = self
            .eval_finite(init)
            .map_or(ScopeBinding::Unknown, ScopeBinding::Finite);
        if let Some(frame) = self.frames.last_mut() {
            frame.bindings.insert(name.to_owned(), binding);
        }
    }

    pub(super) fn lookup(&self, name: &str) -> Option<&FiniteExpr> {
        for frame in self.frames.iter().rev() {
            if let Some(binding) = frame.bindings.get(name) {
                return match binding {
                    ScopeBinding::Finite(expr) => Some(expr),
                    ScopeBinding::Unknown => None,
                };
            }
        }
        None
    }

    pub(super) fn eval_finite(&self, expr: &Expression<'_>) -> Option<FiniteExpr> {
        self.eval_finite_inner(expr, 0)
    }

    fn eval_finite_inner(&self, expr: &Expression<'_>, depth: usize) -> Option<FiniteExpr> {
        if depth >= MAX_EVAL_DEPTH {
            return None;
        }
        match unwrap_ts_wrappers(expr) {
            Expression::StringLiteral(lit) => Some(FiniteExpr::literal(
                no_mistakes_ts_facts::ast::js_literal(lit).into_owned(),
            )),
            Expression::TemplateLiteral(tpl) => {
                let mut acc = FiniteExpr::literal(String::new());
                for (idx, quasi) in tpl.quasis.iter().enumerate() {
                    quasi.value.cooked?;
                    let text = no_mistakes_ts_facts::ast::template_quasi_text(quasi).into_owned();
                    if !text.is_empty() {
                        acc = FiniteExpr::concat(acc, FiniteExpr::literal(text))?;
                    }
                    if let Some(inner) = tpl.expressions.get(idx) {
                        let part = self.eval_finite_inner(inner, depth + 1)?;
                        acc = FiniteExpr::concat(acc, part)?;
                    }
                }
                Some(acc)
            }
            Expression::BinaryExpression(bin) if bin.operator == BinaryOperator::Addition => {
                let left = self.eval_finite_inner(&bin.left, depth + 1)?;
                let right = self.eval_finite_inner(&bin.right, depth + 1)?;
                FiniteExpr::concat(left, right)
            }
            Expression::ConditionalExpression(cond) => {
                let consequent = self.eval_finite_inner(&cond.consequent, depth + 1)?;
                let alternate = self.eval_finite_inner(&cond.alternate, depth + 1)?;
                FiniteExpr::choice(consequent, alternate)
            }
            Expression::Identifier(id) => self.lookup(id.name.as_str()).cloned(),
            _ => None,
        }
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
