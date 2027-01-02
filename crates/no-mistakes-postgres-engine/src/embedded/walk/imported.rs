//! Calls to helpers imported from other modules.
//!
//! The walk sees only this file, so it composes a private hole where the
//! helper's SQL would go and records the call's arguments. The projection step
//! later resolves the import and fills the hole (see `helpers`).
use super::super::helpers::split::{plain, Marker};
use super::super::helpers::{sentinel, ImportedSite, SiteArg};
use super::resolve::functions::provenance::RecoveredSql;
use super::ScopeVisitor;
use crate::fx::FxHashSet;
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{
    CallExpression, Expression, ImportDeclarationSpecifier, ImportOrExportKind, Program, Statement,
};
pub(in crate::embedded::walk) mod args;
mod builder_recovery;
pub(super) mod fixed_loop;
mod imported_arg;
pub(in crate::embedded::walk) use builder_recovery::{recover_call, run_call};
pub(in crate::embedded::walk) use imported_arg::{has_imported_arg, passes_import};
pub(super) mod clause;
#[cfg(test)]
#[macro_use]
pub(super) mod clause_args_test_counter;
#[cfg(not(test))]
#[macro_use]
#[path = "imported/clause_args_noop.rs"]
mod clause_args_test_counter;
pub(super) mod constants;
pub(super) mod static_append;
use args::classify;
/// Local value imports, split into callable names and namespace constant owners.
pub(super) fn value_import_names(
    program: &Program<'_>,
    mut outputs: Option<&mut super::outputs::State>,
    options: &crate::EmbeddedSqlOptions,
) -> (FxHashSet<String>, FxHashSet<String>) {
    let mut names = FxHashSet::default();
    let mut namespaces = FxHashSet::default();
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        if import.import_kind == ImportOrExportKind::Type {
            continue;
        }
        for specifier in import.specifiers.iter().flatten() {
            if let Some(state) = outputs.as_deref_mut() {
                state.import(import, specifier, options);
            }
            match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(import_spec)
                    if import_spec.import_kind != ImportOrExportKind::Type =>
                {
                    names.insert(import_spec.local.name.to_string());
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                    names.insert(default.local.name.to_string());
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => {
                    namespaces.insert(namespace.local.name.to_string());
                }
                _ => {}
            }
        }
    }
    (names, namespaces)
}
impl ScopeVisitor<'_> {
    /// Whether a call to `name` becomes a hole the projection fills: a value
    /// import, or a same-file helper that only a lowered program can recover
    /// (the established same-file machinery keeps precedence).
    pub(super) fn is_hole_helper(&self, name: &str) -> bool {
        if self.shadowed_locally(name) {
            return false;
        }
        // The SQL tag itself is an import too, but it is never a helper.
        if self.imported_names.contains(name) {
            return !self.functions.imported_sql_tags().contains(name);
        }
        self.functions.has_program(name)
            && !self.functions.has_static_helper(name)
            && !self.functions.is_parameter_builder(name)
    }
}
/// Whether the call hands a SQL builder to an imported helper, which may then
/// return that same (mutable) builder.
pub(super) fn passes_builder(visitor: &ScopeVisitor<'_>, call: &CallExpression<'_>) -> bool {
    classify(visitor, call).is_some_and(|(_, builder)| builder.is_some())
}

/// Return the tracked builder and the hole for an imported helper's appends.
/// Same-file helpers also qualify in straight-line code and fixed loops.
pub(in crate::embedded::walk) fn builder_statement(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
) -> Option<(String, RecoveredSql)> {
    let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    let name = callee.name.as_str();
    if let Some(plan) = &visitor.fixed_loop {
        if plan.start == call.span.start {
            return Some((plan.receiver.clone(), plan.hole.clone()));
        }
    }
    let (receiver, args) = builder_args(visitor, call, name)?;
    // The fixed-loop plan above already covers repeated same-file calls.
    // Other same-file calls need per-call analysis outside straight-line code.
    let straight_line = visitor.control_depth == 0
        && visitor.loop_depth == 0
        && !visitor.append_crosses_function(&receiver);
    if !visitor.imported_names.contains(name) && !straight_line {
        return None;
    }
    Some((
        receiver,
        site_hole(
            visitor,
            call,
            name,
            args,
            !visitor.statement_calls.contains(&call.span.start),
        ),
    ))
}

fn builder_args(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    name: &str,
) -> Option<(String, Vec<SiteArg>)> {
    // An executor is an import too, but it consumes the builder rather than extending it.
    if call.optional || !visitor.is_hole_helper(name) || visitor.bindings.contains(name) {
        return None;
    }
    let (args, builder) = classify(visitor, call)?;
    builders_accepted(visitor, name, &args)?;
    let Expression::Identifier(receiver) = unwrap_ts_wrappers(builder?) else {
        return None;
    };
    Some((receiver.name.to_string(), args))
}

/// A same-file helper takes a caller's builder only at a `SQLStatement`
/// parameter; an imported one is checked where its program runs.
fn builders_accepted(visitor: &ScopeVisitor<'_>, name: &str, args: &[SiteArg]) -> Option<()> {
    if visitor.imported_names.contains(name) {
        return Some(());
    }
    args.iter()
        .enumerate()
        .all(|(index, arg)| {
            !matches!(arg, SiteArg::Builder | SiteArg::Fragment(_))
                || visitor.functions.program_takes_builder(name, index)
        })
        .then_some(())
}

fn site_hole(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    name: &str,
    args: Vec<SiteArg>,
    value_used: bool,
) -> RecoveredSql {
    let line = byte_offset_to_line(visitor.source, call.span.start as usize);
    let index = visitor.imported_sites.borrow_mut().intern(
        call.span.start,
        ImportedSite {
            local: name.to_string(),
            member: None,
            kind: crate::embedded::helpers::SiteKind::Sql,
            args,
            value_used,
            line,
            constant: None,
            given: Vec::new(),
        },
    );
    plain(
        sentinel::encode(index),
        Marker {
            line,
            path: None,
            origin: call.span.start,
        },
    )
}

/// Arguments of a same-file call that returns literal text, not a builder.
pub(in crate::embedded::walk) fn clause_args(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
) -> Option<Vec<SiteArg>> {
    record_clause_args!(call.span.start);
    let (args, builder) = args::classify(visitor, call)?;
    (builder.is_none() && !args.iter().any(SiteArg::holds_fragment)).then_some(args)
}
