//! Lexically scoped executor bindings: locals bound to a configured factory
//! call, and function parameters typed with a configured executor type.
//!
//! Unlike the file-wide import names in `bindings.rs`, these only apply
//! inside the declaring block (variables) or function (parameters), stored as
//! source spans so a same-named identifier elsewhere is never matched.

use super::relative::{PendingRelativeSpan, RelativeScopedCandidate};
use super::EmbeddedSqlOptions;
use candidates::classify;
use collector::ScopeCollector;
use oxc_ast::ast::{ImportDeclarationSpecifier, ImportOrExportKind, Program, Statement};
use oxc_ast_visit::Visit;
use oxc_span::Span;
use std::collections::HashMap;

mod candidates;
mod collector;
mod owners;

/// The module itself or any subpath of it (`@example/db/types`); a sibling
/// package sharing the prefix (`@example/dbx`) does not match.
pub fn from_configured_module(source: &str, specifier: &str) -> bool {
    candidates::from_configured_module(source, specifier)
}

pub type PreparedScopes = std::collections::BTreeMap<EmbeddedSqlOptions, ScopedCollection>;

#[doc(hidden)]
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TransactionCallbacks {
    pub parents: crate::fx::FxHashMap<u32, u32>,
    pub opaque_callers: crate::fx::FxHashSet<u32>,
}

pub struct ScopedCollection {
    pub executors: ScopedExecutors,
    pub(super) candidates: Vec<RelativeScopedCandidate>,
    pub(super) spans: Vec<PendingRelativeSpan>,
}

impl ScopedCollection {
    /// Keep one copy of the file's declared types for the profiles that agree on them.
    #[doc(hidden)]
    pub fn share_declared_types<'a>(&mut self, collected: impl IntoIterator<Item = &'a Self>) {
        let module = &mut self.executors.parameters.module;
        if let Some(same) = collected
            .into_iter()
            .map(|other| &other.executors.parameters.module)
            .find(|other| *other == module)
        {
            *module = std::sync::Arc::clone(same);
        }
    }

    /// Unused helper imports must not initialize a resolver projection.
    pub(super) fn prune_unused_diagnostic_candidates(
        &mut self,
        calls: &[super::UndeclaredExecutorType],
    ) {
        if calls.is_empty()
            && self
                .candidates
                .iter()
                .all(|candidate| !candidate.factory && !candidate.type_import)
        {
            self.candidates.clear();
        }
    }
}

pub(super) type UndeclaredReceiverTypes = HashMap<String, super::UndeclaredExecutorType>;

/// Binding name to the source spans in which it is an executor.
#[derive(Debug, Default)]
pub struct ScopedExecutors {
    pub(super) factories: std::collections::HashSet<String>,
    pub(super) provisional_factories: HashMap<String, Vec<u32>>,
    pub(super) parameters: super::receiver_types::Parameters,
    spans: HashMap<String, Vec<Span>>,
    pub(super) transactions: HashMap<String, Vec<Span>>,
    pub(super) transaction_isolation:
        HashMap<u32, no_mistakes_postgres_sql::statement_facts::SqlIsolation>,
    pub(super) opaque_parameters: crate::fx::FxHashSet<u32>,
    pub(super) transaction_parameters: crate::fx::FxHashSet<u32>,
    pub(super) transaction_callback_starts: crate::fx::FxHashSet<u32>,
    pub(super) opaque_transaction_calls: crate::fx::FxHashSet<u32>,
    pub(super) callback_owners: HashMap<u32, Vec<u32>>,
    pub(super) transaction_callbacks: crate::fx::FxHashSet<u32>,
    pub(super) delayed: std::collections::HashSet<u32>,
    pub(super) undeclared: HashMap<u32, HashMap<String, UndeclaredReceiverTypes>>,
    pub(super) undeclared_this: Vec<(Span, UndeclaredReceiverTypes)>,
    pub(super) undeclared_this_exclusions: Vec<Span>,
    pub(super) undeclared_imports: HashMap<String, super::UndeclaredExecutorType>,
}

impl ScopedExecutors {
    pub fn delayed_reference(&self, start: u32) -> bool {
        self.delayed.contains(&start)
    }

    pub(super) fn contains_declaration(&self, name: &str, start: u32) -> bool {
        self.spans
            .get(name)
            .is_some_and(|spans| spans.iter().any(|span| span.start == start))
    }

    pub(super) fn contains(&self, name: &str, position: u32) -> bool {
        self.spans.get(name).is_some_and(|spans| {
            spans
                .iter()
                .any(|span| span.start <= position && position < span.end)
        })
    }

    pub(super) fn add(&mut self, name: &str, span: Span) {
        self.spans.entry(name.to_string()).or_default().push(span);
    }
}

pub fn collect(program: &Program<'_>, options: &EmbeddedSqlOptions) -> ScopedCollection {
    record_embedded_collection!("postgres.scoped.collections");
    let mut imports = classify(program, options);
    let candidates = std::mem::take(&mut imports.candidates);
    let mut visitor = ScopeCollector::from_imports(imports, program.source_text.contains("let"));
    visitor.track_resource_transactions = options.track_transaction_helpers;
    let typed = !options.executor_type_names.is_empty() && !options.import_specifier.is_empty();
    visitor.typed = typed;
    visitor.executor_names.clone_from(&options.executor_names);
    if visitor.needs_walk() || typed {
        visitor.visit_program(program);
        visitor.finish_callback_transactions();
        visitor.finish_transaction_parameters();
        visitor.finish_undeclared_annotations();
        visitor.finish_delayed_receivers();
        if typed {
            visitor.finish_parameters(program, options);
        }
    }
    visitor.found.factories = visitor.factories;
    visitor.found.provisional_factories = visitor.provisional_factories;
    ScopedCollection {
        executors: visitor.found,
        candidates,
        spans: visitor.spans,
    }
}

/// Configured scoped names this file imports from the configured module,
/// as `(factory names, type names)`, using the same matching as the collector.
pub(super) fn matched_names(
    program: &Program<'_>,
    options: &EmbeddedSqlOptions,
) -> (Vec<String>, Vec<String>) {
    let (mut factories, mut types) = (Vec::new(), Vec::new());
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        if !candidates::from_configured_module(
            no_mistakes_ts_facts::ast::js_literal(&import.source).as_ref(),
            &options.import_specifier,
        ) {
            continue;
        }
        for specifier in import.specifiers.iter().flatten() {
            let ImportDeclarationSpecifier::ImportSpecifier(named) = specifier else {
                continue;
            };
            let imported = no_mistakes_ts_facts::ast::module_export_name(&named.imported);
            let type_only = import.import_kind == ImportOrExportKind::Type
                || named.import_kind == ImportOrExportKind::Type;
            if !type_only
                && candidates::contains(&options.executor_factory_names, imported.as_ref())
            {
                factories.push(imported.to_string());
            }
            if candidates::contains(&options.executor_type_names, imported.as_ref()) {
                types.push(imported.to_string());
            }
        }
    }
    (sorted_unique(factories), sorted_unique(types))
}

fn sorted_unique(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names.dedup();
    names
}
