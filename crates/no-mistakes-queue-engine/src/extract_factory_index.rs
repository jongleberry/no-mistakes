//! Index processors and bindings; the queue pass records the workers they use.
use crate::class_fields::ClassFields;
use crate::class_worker::ClassImports;
#[path = "extract_factory_index_imports.rs"]
mod imports;
use no_mistakes_ts_analysis::ts_queues::object_bindings;
use no_mistakes_ts_facts::fx::FxHashMap;
#[cfg(any(test, feature = "test-instrumentation"))]
#[doc(hidden)]
#[path = "object_bindings_test_hook.rs"]
pub mod test_hook;
use oxc_ast::ast::{
    AssignmentTarget, AssignmentTargetPropertyIdentifier, BindingIdentifier, CallExpression, Class,
    Function, ImportDeclaration, NewExpression, Program, VariableDeclaration,
    VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast::ast_kind::AstKind;
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::{ScopeFlags, ScopeId};
use std::cell::Cell;
#[path = "extract_factory_index_model.rs"]
mod model;
#[path = "extract_factory_index_output.rs"]
mod output;
use crate::extract_visitor::ProcessorBindings;
use model::{Binding, Index};
pub(crate) use output::QueueIndex;

pub(crate) fn queue_index<'a>(
    program: &'a Program<'a>,
    roles: &no_mistakes_rule_kernel::config::queues::QueueFactoryRoles,
) -> QueueIndex<'a> {
    let mut index = Index::default();
    index.enabled = imports::may_register_worker(program, roles);
    let mut collector = Collector {
        index,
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
        static_require: collector.index.static_require,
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
        if !self.index.enabled {
            return;
        }
        let next = self.index.scopes.len();
        self.index.scopes.push(FxHashMap::default());
        self.index.parents.push(self.index.scope);
        self.index.var_scopes.push(flags.is_var());
        self.index.scope = next;
    }

    fn leave_scope(&mut self) {
        if self.index.enabled {
            self.index.scope = self.index.parents[self.index.scope];
        }
    }

    fn visit_import_declaration(&mut self, import: &ImportDeclaration<'a>) {
        if self.index.enabled {
            self.index_import(import);
        }
        walk::walk_import_declaration(self, import);
    }

    fn visit_class(&mut self, class: &Class<'a>) {
        self.index.note_class_worker(class, &self.class_imports);
        walk::walk_class(self, class);
    }

    fn visit_binding_identifier(&mut self, id: &BindingIdentifier<'a>) {
        if !self.index.enabled {
            return;
        }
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
        if self.index.enabled && decl.kind == VariableDeclarationKind::Var {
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
        // Any static import can supply a wrapped publisher. Only queue packages
        // are evidence for otherwise unrelated scheduler calls.
        if !self.index.queue_require && call.callee.is_specific_id("require") {
            if let Some(source) = no_mistakes_ts_facts::commonjs::static_source(call) {
                self.index.static_require = true;
                self.index.queue_require = crate::extract_helpers::is_queue_package(&source);
            }
        }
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
            self.index.note_write(id.name.as_str());
        }
        walk::walk_assignment_target(self, target);
    }

    fn visit_assignment_target_property_identifier(
        &mut self,
        property: &AssignmentTargetPropertyIdentifier<'a>,
    ) {
        self.index.note_write(property.binding.name.as_str());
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
