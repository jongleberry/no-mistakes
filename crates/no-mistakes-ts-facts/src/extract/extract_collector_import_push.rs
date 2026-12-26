use super::{
    import_line_at, record_eager_require, ExtractedImport, ImportCollector, ImportKind,
    ImportOperationFlags,
};
use oxc_ast::ast::TSModuleReference;

impl ImportCollector {
    pub(super) fn push(&mut self, specifier: &str, kind: ImportKind, byte_offset: usize) {
        self.push_with_side_effect(
            specifier,
            kind,
            byte_offset,
            ImportOperationFlags::default(),
        );
    }

    pub(super) fn push_computed(&mut self, specifier: &str, kind: ImportKind, byte_offset: usize) {
        self.push_with_side_effect(
            specifier,
            kind,
            byte_offset,
            ImportOperationFlags {
                computed: true,
                ..ImportOperationFlags::default()
            },
        );
    }

    pub(super) fn push_reexport(
        &mut self,
        specifier: &str,
        kind: ImportKind,
        byte_offset: usize,
        mixed_type_and_value: bool,
    ) {
        self.push_with_side_effect(
            specifier,
            kind,
            byte_offset,
            ImportOperationFlags {
                re_export: true,
                mixed_type_and_value,
                ..ImportOperationFlags::default()
            },
        );
    }

    pub(super) fn push_with_side_effect(
        &mut self,
        specifier: &str,
        kind: ImportKind,
        byte_offset: usize,
        flags: ImportOperationFlags,
    ) {
        if self.keeps_import(kind) && !specifier.is_empty() {
            record_eager_require(self, specifier, kind, flags.computed);
            let import = self.import_site(specifier, kind, byte_offset, flags);
            if self.deferred_field_owner.is_some() {
                self.instance_field_imports.push(self.imports.len());
            }
            self.imports.push(import);
        }
    }

    pub(super) fn keeps_import(&self, kind: ImportKind) -> bool {
        !self.suppress_imports
            || (self.collect_suppressed_runtime_imports
                && matches!(
                    kind,
                    ImportKind::Dynamic | ImportKind::Require | ImportKind::RequireResolve
                ))
    }

    pub(super) fn import_site(
        &self,
        specifier: &str,
        kind: ImportKind,
        byte_offset: usize,
        flags: ImportOperationFlags,
    ) -> ExtractedImport {
        let runtime_import = matches!(
            kind,
            ImportKind::Dynamic | ImportKind::Require | ImportKind::RequireResolve
        );

        // Flag a runtime import in the callback directly forming an exported
        // value (e.g. `next/dynamic(() => import('./Foo'))`) so the edge
        // survives reachability analysis. Limit it to one function level below
        // the exported initializer so deeper, uninvoked nested imports keep
        // their normal call-scope pruning.
        let runtime_reachable = runtime_import
            && self
                .runtime_reachable_base_depth
                .is_some_and(|base| self.function_stack.len() <= base + 1);
        ExtractedImport {
            specifier: specifier.to_string(),
            kind,
            line: import_line_at(&self.line_starts, byte_offset),
            function_scope: self.function_stack.last().cloned(),
            function_scope_id: self.current_function_id(),
            side_effect_only: flags.side_effect_only,
            re_export: flags.re_export,
            runtime_reachable,
            mixed_type_and_value: flags.mixed_type_and_value,
            computed: flags.computed,
        }
    }

    pub(super) fn note_import_equals_require(
        &mut self,
        declaration: &oxc_ast::ast::TSImportEqualsDeclaration<'_>,
    ) {
        let TSModuleReference::ExternalModuleReference(reference) = &declaration.module_reference
        else {
            return;
        };
        let kind = if declaration.import_kind.is_type() {
            ImportKind::Type
        } else {
            ImportKind::Require
        };
        let line = import_line_at(&self.line_starts, declaration.span.start as usize);
        // External module references inside a TS module block are only
        // legal in an ambient context. Keep their source kind for reporting.
        if self.module_block_depth > 0 {
            let facts = &mut self.namespace.facts;
            facts.ambient_import_equals.push(facts.import_equals.len());
        }
        self.namespace.facts.import_equals.push(ExtractedImport {
            specifier: crate::ast::js_literal(&reference.expression).into_owned(),
            kind,
            line,
            function_scope: None,
            function_scope_id: None,
            side_effect_only: false,
            re_export: false,
            runtime_reachable: false,
            mixed_type_and_value: false,
            computed: false,
        });
    }
}
