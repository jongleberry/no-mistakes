//! Index processors and bindings; the queue pass records the workers they use.
use crate::class_fields::ClassFields;
use crate::class_worker::ClassImports;
use crate::extract_helpers::{export_name, is_queue_package};
use no_mistakes_ts_analysis::ts_queues::object_bindings::{self, ObjectBindings};
use no_mistakes_ts_facts::fx::FxHashMap;
#[cfg(any(test, feature = "test-instrumentation"))]
#[doc(hidden)]
#[path = "object_bindings_test_hook.rs"]
pub mod test_hook;
use oxc_ast::ast::{
    AssignmentTarget, AssignmentTargetPropertyIdentifier, BindingIdentifier, CallExpression, Class,
    Function, ImportDeclaration, ImportDeclarationSpecifier, NewExpression, Program,
    VariableDeclaration, VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast::ast_kind::AstKind;
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::{ScopeFlags, ScopeId};
use std::cell::Cell;
#[path = "extract_factory_index_model.rs"]
mod model;
use crate::extract_visitor::ProcessorBindings;
use model::{Binding, Index};

pub(crate) struct QueueIndex<'a> {
    pub queue_require: bool,
    pub processor_consts: ProcessorBindings<'a>,
    pub processor_spans: Vec<(u32, u32, u32)>,
    pub object_bindings: ObjectBindings<'a>,
    pub class_fields: ClassFields<'a>,
}

pub(crate) fn queue_index<'a>(
    program: &'a Program<'a>,
    roles: &no_mistakes_rule_kernel::config::queues::QueueFactoryRoles,
) -> QueueIndex<'a> {
    let mut collector = Collector {
        index: Index::default(),
        processor_consts: Default::default(),
        roles,
        object_bindings: object_bindings::Collector::default(),
        class_fields: ClassFields::default(),
        class_imports: ClassImports::default(),
    };
    collector.visit_program(program);
    let mut bindings = collector.processor_consts;
    QueueIndex {
        queue_require: collector.index.queue_require,
        processor_spans: collector.index.processor_spans(&mut bindings.local_bodies),
        processor_consts: bindings,
        object_bindings: collector.object_bindings.into_bindings(),
        class_fields: collector.class_fields,
    }
}

struct Collector<'a, 'r> {
    index: Index,
    processor_consts: ProcessorBindings<'a>,
    roles: &'r no_mistakes_rule_kernel::config::queues::QueueFactoryRoles,
    object_bindings: object_bindings::Collector<'a>,
    class_fields: ClassFields<'a>,
    class_imports: ClassImports,
}

impl<'a> Visit<'a> for Collector<'a, '_> {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        #[cfg(any(test, feature = "test-instrumentation"))]
        if matches!(kind, AstKind::Program(_)) {
            test_hook::note_program_visit();
        }
        self.processor_consts.note_enum(kind);
        self.object_bindings.enter_node(kind);
        self.class_fields.enter_node(kind);
    }

    fn leave_node(&mut self, kind: AstKind<'a>) {
        self.object_bindings.leave_node(kind);
        self.class_fields.leave_node(kind);
    }

    fn enter_scope(&mut self, flags: ScopeFlags, scope_id: &Cell<Option<ScopeId>>) {
        self.object_bindings.enter_scope(scope_id);
        let next = self.index.scopes.len();
        self.index.scopes.push(FxHashMap::default());
        self.index.parents.push(self.index.scope);
        self.index.var_scopes.push(flags.is_var());
        self.index.scope = next;
    }

    fn leave_scope(&mut self) {
        self.index.scope = self.index.parents[self.index.scope];
    }

    fn visit_import_declaration(&mut self, import: &ImportDeclaration<'a>) {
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
                } else {
                    Binding::Other
                };
                self.index
                    .factories
                    .insert(spec.local.name.to_string(), binding);
                self.index.insert(spec.local.name.as_str(), binding);
            }
        }
        walk::walk_import_declaration(self, import);
    }

    fn visit_class(&mut self, class: &Class<'a>) {
        self.index.note_class_worker(class, &self.class_imports);
        walk::walk_class(self, class);
    }

    fn visit_binding_identifier(&mut self, id: &BindingIdentifier<'a>) {
        self.index.scopes[self.index.scope]
            .entry(id.name.to_string())
            .or_insert(Binding::Other);
    }

    fn visit_function(&mut self, func: &Function<'a>, flags: ScopeFlags) {
        if func.is_function_declaration() {
            if let Some(id) = &func.id {
                self.processor_consts.note_wrapper(func, id);
                self.index
                    .insert(id.name.as_str(), Binding::Callable(func.span));
            }
        }
        walk::walk_function(self, func, flags);
    }

    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        if decl.kind == VariableDeclarationKind::Var {
            self.index.hoist_variables(decl);
        }
        let previous = self.index.immutable;
        self.index.immutable = decl.kind == VariableDeclarationKind::Const;
        walk::walk_variable_declaration(self, decl);
        self.index.immutable = previous;
    }

    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if self.index.immutable {
            let decl = self.alloc(decl);
            self.index
                .note_const(&mut self.processor_consts.values, decl);
        }
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.index.note_require(call);
        self.index.worker(
            &call.callee,
            &call.arguments,
            false,
            (&self.class_imports, self.roles),
            call.span.start,
        );
        walk::walk_call_expression(self, call);
    }

    fn visit_assignment_target(&mut self, target: &AssignmentTarget<'a>) {
        self.class_fields.write_target(target);
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = target {
            self.index
                .writes
                .push((self.index.scope, id.name.to_string()));
        }
        walk::walk_assignment_target(self, target);
    }

    fn visit_assignment_target_property_identifier(
        &mut self,
        property: &AssignmentTargetPropertyIdentifier<'a>,
    ) {
        self.index
            .writes
            .push((self.index.scope, property.binding.name.to_string()));
        walk::walk_assignment_target_property_identifier(self, property);
    }

    fn visit_new_expression(&mut self, expr: &NewExpression<'a>) {
        self.index.worker(
            &expr.callee,
            &expr.arguments,
            true,
            (&self.class_imports, self.roles),
            expr.span.start,
        );
        walk::walk_new_expression(self, expr);
    }
}
