use super::{ImportBinding, ImportContext};
use crate::codebase::ts_resolver::ImportResolution;
use oxc_ast::ast::{Expression, FunctionBody};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod body_writes;
mod require;
pub(in crate::integration_tests::test_config) use body_writes::body_written_locals;
use require::{
    is_any_literal_require_expr, is_literal_require_expr, is_nested_literal_require_expr,
};

pub(in crate::integration_tests::test_config) type ExprMap<'a> =
    BTreeMap<String, &'a Expression<'a>>;
pub(in crate::integration_tests::test_config) type FnMap<'a> =
    BTreeMap<String, &'a FunctionBody<'a>>;

#[derive(Clone, Copy)]
pub(in crate::integration_tests::test_config) struct ModuleScope<'a, 'r> {
    pub(in crate::integration_tests::test_config) bindings: &'r ExprMap<'a>,
    pub(in crate::integration_tests::test_config) imports: &'r BTreeMap<String, ImportBinding>,
    pub(in crate::integration_tests::test_config) reassigned: &'r BTreeSet<String>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::integration_tests::test_config) enum TestScope {
    #[default]
    Project,
    Test,
    Suite,
}

impl TestScope {
    pub(in crate::integration_tests::test_config) fn is_nested(self) -> bool {
        self != Self::Project
    }
}
pub(in crate::integration_tests::test_config) struct Context<'a, 'r> {
    pub(in crate::integration_tests::test_config) test_scope: TestScope,
    pub(in crate::integration_tests::test_config) source: &'a str,
    pub(in crate::integration_tests::test_config) bindings: ExprMap<'a>,
    pub(in crate::integration_tests::test_config) module: Option<ModuleScope<'a, 'r>>,
    pub(in crate::integration_tests::test_config) functions: FnMap<'a>,
    pub(in crate::integration_tests::test_config) imports: BTreeMap<String, ImportBinding>,
    pub(in crate::integration_tests::test_config) resolver: &'r dyn ImportResolution,
    /// A mapped runner resolves project strings here even in imported arrays.
    pub(in crate::integration_tests::test_config) project_base: Option<std::sync::Arc<Path>>,
    pub(in crate::integration_tests::test_config) path: &'r Path,
    pub(in crate::integration_tests::test_config) seen: &'r mut BTreeSet<PathBuf>,
    pub(in crate::integration_tests::test_config) local_seen: &'r mut BTreeSet<String>,
    pub(in crate::integration_tests::test_config) object_seen: &'r mut BTreeSet<String>,
    pub(in crate::integration_tests::test_config) reassigned: BTreeSet<String>,
}

impl<'a> Context<'a, '_> {
    pub(in crate::integration_tests::test_config) fn with_binding_scope<T>(
        &mut self,
        name: &str,
        expr: &Expression<'_>,
        run: impl FnOnce(&mut Context<'a, '_>) -> T,
    ) -> T {
        if self.is_module_binding(name, expr) {
            self.with_module_scope(run)
        } else {
            run(self)
        }
    }

    pub(in crate::integration_tests::test_config) fn with_module_scope<T>(
        &mut self,
        run: impl FnOnce(&mut Context<'a, '_>) -> T,
    ) -> T {
        let Some(module) = self.module else {
            return run(self);
        };
        let mut scoped = Context {
            project_base: self.project_base.clone(),
            test_scope: self.test_scope,
            source: self.source,
            bindings: module.bindings.clone(),
            module: None,
            functions: self.functions.clone(),
            imports: module.imports.clone(),
            resolver: self.resolver,
            path: self.path,
            seen: self.seen,
            local_seen: self.local_seen,
            object_seen: self.object_seen,
            reassigned: module.reassigned.clone(),
        };
        run(&mut scoped)
    }

    pub(in crate::integration_tests::test_config) fn module_require_import(
        &self,
        name: &str,
        expr: &Expression<'_>,
    ) -> Option<ImportBinding> {
        let is_module = self.module.is_none() || self.is_module_binding(name, expr);
        let reassigned = self.module.map_or(&self.reassigned, |m| m.reassigned);
        if !is_module || reassigned.contains(name) || !is_literal_require_expr(expr) {
            return None;
        }
        let imports = self.module.map_or(&self.imports, |m| m.imports);
        imports.get(name).cloned()
    }

    pub(in crate::integration_tests::test_config) fn is_unresolved_require_binding(
        &self,
        name: &str,
    ) -> bool {
        let Some(expr) = self.bindings.get(name).copied() else {
            return false;
        };
        let is_module = self.module.is_none() || self.is_module_binding(name, expr);
        if !is_module {
            return false;
        }
        let reassigned = self.module.map_or(&self.reassigned, |m| m.reassigned);
        (reassigned.contains(name) && is_any_literal_require_expr(expr))
            || is_nested_literal_require_expr(expr)
    }

    pub(in crate::integration_tests::test_config) fn is_module_binding(
        &self,
        name: &str,
        expr: &Expression<'_>,
    ) -> bool {
        self.module.is_some_and(|m| {
            m.bindings
                .get(name)
                .is_some_and(|me| std::ptr::eq(*me, expr))
        })
    }
}

pub(in crate::integration_tests::test_config) fn written_binding_names(
    program: &oxc_ast::ast::Program<'_>,
    bindings: &ExprMap<'_>,
) -> BTreeSet<String> {
    let reassigned =
        crate::integration_tests::test_config::shared::reassigned_program_names(program);
    let mut written = reassigned.clone();
    let mut filtered = bindings.clone();
    crate::playwright::playwright_config::exclude_written(program, &mut filtered);
    for name in bindings.keys() {
        if !filtered.contains_key(name) && !is_stable_primitive(name, bindings, &reassigned) {
            written.insert(name.clone());
        }
    }
    written
}

pub(super) fn is_stable_primitive(
    name: &str,
    bindings: &ExprMap<'_>,
    reassigned: &BTreeSet<String>,
) -> bool {
    let mut seen = BTreeSet::new();
    let mut current = name;
    while seen.insert(current) {
        if reassigned.contains(current) {
            return false;
        }
        let Some(expr) = bindings.get(current) else {
            return false;
        };
        match crate::codebase::ts_source::unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => current = id.name.as_str(),
            other => return is_primitive_literal(other),
        }
    }
    false
}

fn is_primitive_literal(expression: &Expression<'_>) -> bool {
    match crate::codebase::ts_source::unwrap_ts_wrappers(expression) {
        Expression::StringLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_)
        | Expression::BigIntLiteral(_) => true,
        Expression::TemplateLiteral(template) => template.expressions.is_empty(),
        _ => false,
    }
}

impl ImportContext for Context<'_, '_> {
    fn resolver(&self) -> &dyn ImportResolution {
        self.resolver
    }

    fn seen(&mut self) -> &mut BTreeSet<PathBuf> {
        self.seen
    }
}
