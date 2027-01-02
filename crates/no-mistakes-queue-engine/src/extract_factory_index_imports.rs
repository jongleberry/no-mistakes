use super::{Binding, Collector};
use crate::extract_helpers::{export_name, is_queue_package};
use no_mistakes_rule_kernel::config::queues::QueueFactoryRoles;
use oxc_ast::ast::{ImportDeclaration, ImportDeclarationSpecifier, Program, Statement};

/// Only imported constructors, decorators and configured worker factories
/// need an index of candidate processor bodies. Sender-only modules still
/// collect their lexical bindings, constants and CommonJS calls.
pub(super) fn may_register_worker(program: &Program<'_>, roles: &QueueFactoryRoles) -> bool {
    !roles.worker.is_empty()
        || program.body.iter().any(|stmt| {
            let Statement::ImportDeclaration(import) = stmt else {
                return false;
            };
            let source = no_mistakes_ts_facts::ast::js_literal(&import.source);
            is_queue_package(&source) || source == crate::class_worker::PROCESSOR_PACKAGE
                || import.specifiers.iter().flatten().any(|spec| matches!(spec,
                    ImportDeclarationSpecifier::ImportSpecifier(spec) if worker_candidate(&export_name(&spec.imported))
                ))
        })
}

// A barrel can expose a worker. Resolution verifies its identity before
// any candidate contributes edges.
fn worker_candidate(name: &str) -> bool {
    matches!(name, "Worker" | "BroadcastWorker")
}

impl Collector<'_, '_> {
    pub(super) fn index_import(&mut self, import: &ImportDeclaration<'_>) {
        self.class_imports.note(import);
        let package =
            is_queue_package(no_mistakes_ts_facts::ast::js_literal(&import.source).as_ref());
        for spec in import.specifiers.iter().flatten() {
            if let ImportDeclarationSpecifier::ImportSpecifier(spec) = spec {
                let imported = export_name(&spec.imported);
                let binding = if package
                    && crate::extract_helpers::is_worker_class(
                        no_mistakes_ts_facts::ast::js_literal(&import.source).as_ref(),
                        &imported,
                    ) {
                    Binding::Constructor
                } else if let Some(role) = self.roles.worker.iter().find(|r| r.callee == imported) {
                    Binding::Factory(role.processor)
                } else if worker_candidate(&imported) {
                    Binding::Constructor
                } else {
                    Binding::Other
                };
                self.index
                    .factories
                    .insert(spec.local.name.to_string(), binding);
                self.index.insert(spec.local.name.as_str(), binding);
            }
        }
    }
}
