//! Pre-scan for reassigned bindings, mutated members, and shadowed type names
//! used by `value_uses`.

use crate::fx::FxHashSet;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentTarget, Expression, ImportDeclaration, ImportDeclarationSpecifier, Program,
    SimpleAssignmentTarget, TSEnumDeclaration, TSImportEqualsDeclaration, TSInterfaceDeclaration,
    TSTypeAliasDeclaration, UpdateExpression,
};
use oxc_ast_visit::{walk, Visit};

#[derive(Default)]
pub(super) struct PreScan {
    pub(super) reassigned: FxHashSet<String>,
    pub(super) shadowed_types: FxHashSet<String>,
}

impl PreScan {
    pub(super) fn run(program: &Program<'_>) -> Self {
        let mut out = Self::default();
        out.visit_program(program);
        out
    }

    fn note_member_root(&mut self, expr: &Expression<'_>) {
        let mut current = unwrap_ts_wrappers(expr);
        while let Some(member) = current.get_member_expr() {
            current = unwrap_ts_wrappers(member.object());
        }
        if let Expression::Identifier(id) = current {
            self.reassigned.insert(id.name.to_string());
        }
    }
}

impl<'a> Visit<'a> for PreScan {
    fn visit_assignment_target(&mut self, target: &AssignmentTarget<'a>) {
        match target {
            AssignmentTarget::AssignmentTargetIdentifier(id) => {
                self.reassigned.insert(id.name.to_string());
            }
            AssignmentTarget::StaticMemberExpression(member) => {
                self.note_member_root(&member.object);
            }
            AssignmentTarget::ComputedMemberExpression(member) => {
                self.note_member_root(&member.object);
            }
            _ => {}
        }
        walk::walk_assignment_target(self, target);
    }

    fn visit_update_expression(&mut self, expr: &UpdateExpression<'a>) {
        match &expr.argument {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
                self.reassigned.insert(id.name.to_string());
            }
            SimpleAssignmentTarget::StaticMemberExpression(member) => {
                self.note_member_root(&member.object);
            }
            SimpleAssignmentTarget::ComputedMemberExpression(member) => {
                self.note_member_root(&member.object);
            }
            _ => {}
        }
        walk::walk_update_expression(self, expr);
    }

    fn visit_ts_type_alias_declaration(&mut self, decl: &TSTypeAliasDeclaration<'a>) {
        self.shadowed_types.insert(decl.id.name.to_string());
        walk::walk_ts_type_alias_declaration(self, decl);
    }

    fn visit_ts_interface_declaration(&mut self, decl: &TSInterfaceDeclaration<'a>) {
        self.shadowed_types.insert(decl.id.name.to_string());
        walk::walk_ts_interface_declaration(self, decl);
    }

    fn visit_ts_enum_declaration(&mut self, decl: &TSEnumDeclaration<'a>) {
        self.shadowed_types.insert(decl.id.name.to_string());
        walk::walk_ts_enum_declaration(self, decl);
    }

    fn visit_ts_import_equals_declaration(&mut self, decl: &TSImportEqualsDeclaration<'a>) {
        if decl.import_kind.is_type() {
            self.shadowed_types.insert(decl.id.name.to_string());
        }
        walk::walk_ts_import_equals_declaration(self, decl);
    }

    fn visit_import_declaration(&mut self, decl: &ImportDeclaration<'a>) {
        for specifier in decl.specifiers.iter().flatten() {
            let is_type = decl.import_kind.is_type()
                || matches!(
                    specifier,
                    ImportDeclarationSpecifier::ImportSpecifier(named)
                        if named.import_kind.is_type()
                );
            if is_type {
                self.shadowed_types
                    .insert(specifier.local().name.to_string());
            }
        }
        walk::walk_import_declaration(self, decl);
    }
}
