use super::asset_uses::AssetBindings;
use super::bindings::{string_literal, Bindings};
use super::{Accessor, Binding, JsonKeyUseIndex, JsonKeyUses};
use oxc_ast::ast::*;
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::Semantic;
use oxc_span::Span;
use oxc_syntax::{scope::ScopeFlags, symbol::SymbolId};
use std::path::Path;

mod calls;
mod definitions;
mod exports;
mod loaders;
use loaders::{module_path, LoaderOrigin, LoaderResolver};

pub(super) fn collect<'a>(
    index: &JsonKeyUseIndex,
    path: &Path,
    program: &Program<'a>,
    semantic: &Semantic<'a>,
) -> JsonKeyUses {
    let mut visitor = KeyVisitor {
        index,
        bindings: Bindings {
            semantic,
            names: &index.accessors,
        },
        assets: AssetBindings::new(path, &index.assets, program),
        loaders: LoaderResolver::default(),
        enclosing_accessor: None,
        accessor_initializer: None,
        direct_callee: None,
        member_object: None,
        loader_member_object: None,
        captured_factory_call: None,
        captured_factory_member: None,
        uses: JsonKeyUses::default(),
    };
    visitor.visit_program(program);
    visitor.uses.assets = visitor.assets.finish();
    visitor.uses
}

struct KeyVisitor<'a, 's> {
    index: &'s JsonKeyUseIndex,
    bindings: Bindings<'a, 's>,
    assets: AssetBindings<'s>,
    loaders: LoaderResolver,
    enclosing_accessor: Option<(&'a str, SymbolId)>,
    accessor_initializer: Option<Span>,
    direct_callee: Option<Span>,
    member_object: Option<Span>,
    loader_member_object: Option<Span>,
    captured_factory_call: Option<Span>,
    captured_factory_member: Option<Span>,
    uses: JsonKeyUses,
}

impl<'a> KeyVisitor<'a, '_> {
    fn escape(&mut self, accessor: Option<Accessor>) {
        if let Some(accessor) = accessor {
            self.uses.accessors.entry(accessor).or_default().escaped = true;
        }
    }
}

impl<'a> Visit<'a> for KeyVisitor<'a, '_> {
    fn visit_function(&mut self, function: &Function<'a>, flags: ScopeFlags) {
        let id = function
            .id
            .as_ref()
            .filter(|_| self.accessor_initializer != Some(function.span));
        if let Some(id) = id {
            self.with_definition(id, None, |visitor| {
                walk::walk_function(visitor, function, flags)
            });
        } else {
            walk::walk_function(self, function, flags);
        }
    }

    fn visit_variable_declarator(&mut self, variable: &VariableDeclarator<'a>) {
        self.walk_variable(variable);
    }

    fn visit_identifier_reference(&mut self, identifier: &IdentifierReference<'a>) {
        let reference = self
            .bindings
            .semantic
            .scoping()
            .get_reference(identifier.reference_id());
        if !reference.is_value() {
            return;
        }
        if let Some(symbol) = reference.symbol_id() {
            self.assets.reference(symbol, self.enclosing_accessor);
        }
        let origin = self
            .loaders
            .identifier_origin(self.bindings.semantic, identifier);
        if self.direct_callee != Some(identifier.span)
            && self.captured_factory_member != Some(identifier.span)
        {
            // Once passed or assigned as a value, a loader or factory can be
            // called under another name with no call site to inspect.
            self.uses.dynamic_loader |=
                matches!(origin, Some(LoaderOrigin::Loader | LoaderOrigin::Factory));
            self.escape_value(identifier);
        }
        if self.member_object != Some(identifier.span) {
            if self.loader_member_object != Some(identifier.span) {
                self.uses.dynamic_loader |= origin == Some(LoaderOrigin::ModuleNamespace);
            }
            self.escape_namespace(identifier);
        }
    }

    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        if self.direct_callee != Some(member.span) {
            self.note_loader_member_escape(
                member.span,
                &member.object,
                member.property.name.as_str(),
            );
            self.escape(
                self.bindings
                    .member(&member.object, member.property.name.as_str()),
            );
        }
        self.with_member_object(&member.object, |visitor| {
            walk::walk_static_member_expression(visitor, member);
        });
    }

    fn visit_computed_member_expression(&mut self, member: &ComputedMemberExpression<'a>) {
        self.walk_computed_member(member);
    }

    fn visit_export_declaration(&mut self, export: &ExportDeclaration<'a>) {
        self.export_declaration(export);
        walk::walk_export_declaration(self, export);
    }

    fn visit_export_default_declaration(&mut self, export: &ExportDefaultDeclaration<'a>) {
        self.export_default(export);
        if !matches!(
            export.declaration,
            ExportDefaultDeclarationKind::Identifier(_)
        ) {
            walk::walk_export_default_declaration(self, export);
        }
    }

    fn visit_export_named_declaration(&mut self, export: &ExportNamedDeclaration<'a>) {
        self.export_named(export);
    }

    fn visit_export_from_declaration(&mut self, export: &ExportFromDeclaration<'a>) {
        self.export_from(export);
    }

    fn visit_export_all_declaration(&mut self, export: &ExportAllDeclaration<'a>) {
        self.export_all(export);
    }

    fn visit_ts_import_equals_declaration(&mut self, import: &TSImportEqualsDeclaration<'a>) {
        if !import.import_kind.is_type() {
            if let TSModuleReference::ExternalModuleReference(reference) = &import.module_reference
            {
                let source = no_mistakes_ts_facts::ast::js_literal(&reference.expression);
                self.escape_module(Some(source.as_ref()));
            }
        }
        walk::walk_ts_import_equals_declaration(self, import);
    }

    fn visit_import_expression(&mut self, import: &ImportExpression<'a>) {
        self.escape_module(module_path(&import.source).as_deref());
        walk::walk_import_expression(self, import);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.walk_call(call);
    }
}
