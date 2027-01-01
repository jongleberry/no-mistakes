//! Trace potential sources only when a loader's result was not proven.
use super::link::Linker;
use crate::codebase::ts_source::facts::react_analysis::usages::LoaderGap;
use crate::react_traits::analyze::import_table::ImportTable;
use oxc_ast::{
    ast::{Expression, IdentifierReference, ImportExpression},
    AstKind,
};
use oxc_ast_visit::Visit;
use oxc_semantic::{Semantic, SymbolId};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

pub(super) struct Context<'a, 'b> {
    pub semantic: &'b Semantic<'a>,
    pub imports: &'b ImportTable,
    pub locals: &'b HashMap<String, String>,
}

impl<'a> Context<'a, '_> {
    pub fn evidence(&self, exprs: &[&Expression<'a>], wrapper: Option<SymbolId>) -> LoaderGap {
        let mut visitor = Sources {
            context: self,
            seen: HashSet::new(),
            gap: LoaderGap::default(),
        };
        for expr in exprs {
            visitor.visit_expression(expr);
        }
        if let Some(symbol) = wrapper {
            visitor.writes(symbol);
        }
        visitor.gap
    }
}

struct Sources<'a, 'b> {
    context: &'b Context<'a, 'b>,
    seen: HashSet<SymbolId>,
    gap: LoaderGap,
}

impl Sources<'_, '_> {
    fn writes(&mut self, symbol: SymbolId) {
        let semantic = self.context.semantic;
        for reference in semantic.symbol_references(symbol).filter(|r| r.is_write()) {
            if let AstKind::AssignmentExpression(assign) =
                semantic.nodes().parent_kind(reference.node_id())
            {
                self.visit_expression(&assign.right);
            }
        }
    }
}

impl<'a> Visit<'a> for Sources<'a, '_> {
    fn visit_import_expression(&mut self, import: &ImportExpression<'a>) {
        match no_mistakes_ts_facts::extract::static_import_specifier(&import.source) {
            Some(module) => self.gap.modules.push(module),
            None => self.gap.computed = true,
        }
    }
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        let semantic = self.context.semantic;
        let scope = semantic.scoping();
        let Some(symbol) = scope.get_reference(id.reference_id()).symbol_id() else {
            return;
        };
        // Keep a long chain of aliases from exhausting the visitor stack.
        if self.seen.len() >= 64 {
            self.gap.computed = true;
            return;
        }
        if !self.seen.insert(symbol) {
            return;
        }
        if scope.get_root_binding(id.name) == Some(symbol) {
            if let Some(import) = self.context.imports.get(id.name.as_str()) {
                self.gap
                    .modules
                    .extend(import.module.to_str().map(str::to_owned));
                return;
            }
            if let Some(export) = self.context.locals.get(id.name.as_str()) {
                self.gap.locals.push(export.clone());
            }
        }
        match semantic.symbol_declaration(symbol).kind() {
            AstKind::VariableDeclarator(var) => {
                if let Some(init) = &var.init {
                    self.visit_expression(init);
                }
            }
            AstKind::Function(f) => {
                if let Some(body) = &f.body {
                    self.visit_function_body(body);
                }
            }
            _ => {}
        }
        self.writes(symbol);
    }
}

pub(super) fn relevant(gap: &LoaderGap, file: &Path, linker: &Linker<'_>) -> bool {
    // A computed import can still name any module, even beside a fixed import.
    if gap.computed
        || gap
            .modules
            .iter()
            .any(|source| linker.may_load(source, file))
    {
        return true;
    }
    if !super::helpers::same_path(file, linker.target) {
        return false;
    }
    gap.locals
        .iter()
        .any(|name| super::helpers::callsite_symbol_matches(name, linker.symbol))
        || (gap.modules.is_empty()
            && gap.locals.is_empty()
            && super::helpers::callsite_symbol_matches(&gap.wrapper, linker.symbol))
}
