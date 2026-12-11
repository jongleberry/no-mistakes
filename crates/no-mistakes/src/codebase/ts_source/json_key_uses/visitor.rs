use super::asset_uses::AssetBindings;
use super::bindings::{string_literal, Bindings};
use super::{Accessor, Binding, JsonKeyUseIndex, JsonKeyUses};
use oxc_ast::ast::*;
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::Semantic;
use oxc_span::{GetSpan, Span};
use oxc_syntax::{scope::ScopeFlags, symbol::SymbolId};
use std::path::Path;

mod calls;
mod exports;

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
        enclosing_accessor: None,
        direct_callee: None,
        member_object: None,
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
    enclosing_accessor: Option<(&'a str, SymbolId)>,
    direct_callee: Option<Span>,
    member_object: Option<Span>,
    uses: JsonKeyUses,
}

impl<'a> KeyVisitor<'a, '_> {
    fn escape(&mut self, accessor: Option<Accessor>) {
        if let Some(accessor) = accessor {
            self.uses.accessors.entry(accessor).or_default().escaped = true;
        }
    }

    fn with_definition(&mut self, id: &BindingIdentifier<'a>, visit: impl FnOnce(&mut Self)) {
        let outer = self.enclosing_accessor;
        self.enclosing_accessor = self
            .index
            .accessors
            .contains(id.name.as_str())
            .then_some((id.name.as_str(), id.symbol_id()));
        visit(self);
        self.enclosing_accessor = outer;
    }
}

impl<'a> Visit<'a> for KeyVisitor<'a, '_> {
    fn visit_function(&mut self, function: &Function<'a>, flags: ScopeFlags) {
        if let Some(id) = &function.id {
            self.with_definition(id, |visitor| walk::walk_function(visitor, function, flags));
        } else {
            walk::walk_function(self, function, flags);
        }
    }

    fn visit_variable_declarator(&mut self, variable: &VariableDeclarator<'a>) {
        if let BindingPattern::BindingIdentifier(id) = &variable.id {
            if self.index.accessors.contains(id.name.as_str())
                && self.bindings.is_callable_definition(id.symbol_id())
            {
                self.with_definition(id, |visitor| {
                    walk::walk_variable_declarator(visitor, variable)
                });
                return;
            }
        }
        walk::walk_variable_declarator(self, variable);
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
        if self.direct_callee != Some(identifier.span) {
            self.escape(self.bindings.identifier(identifier));
        }
        if self.member_object != Some(identifier.span) {
            self.escape_namespace(identifier);
        }
    }

    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        if self.direct_callee != Some(member.span) {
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
        if let Some(name) = string_literal(&member.expression) {
            if self.direct_callee != Some(member.span) {
                self.escape(self.bindings.member(&member.object, name));
            }
            self.with_member_object(&member.object, |visitor| {
                walk::walk_computed_member_expression(visitor, member);
            });
        } else {
            walk::walk_computed_member_expression(self, member);
        }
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
        let source = export.source.value.as_str();
        self.assets.opaque_source(source);
        if !export.export_kind.is_type() {
            self.uses.star_exports.extend(source.map(str::to_owned));
        }
    }

    fn visit_import_expression(&mut self, import: &ImportExpression<'a>) {
        self.escape_module(string_literal(&import.source));
        walk::walk_import_expression(self, import);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let callee = call.callee.get_inner_expression();
        if matches!(callee, Expression::Identifier(id) if id.name == "require") {
            self.escape_module(
                call.arguments
                    .first()
                    .and_then(Argument::as_expression)
                    .and_then(string_literal),
            );
        }
        if let Some(accessor) = self.callee(callee) {
            self.call(accessor, call);
        } else {
            let origin = self
                .bindings
                .derived_from(callee)
                .and_then(|origin| self.callee(origin));
            self.escape(origin);
        }
        let outer = self.direct_callee.replace(callee.span());
        walk::walk_call_expression(self, call);
        self.direct_callee = outer;
    }
}
