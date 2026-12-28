//! Module constants used by builders and by plain template helpers.
use super::lexical::FragmentBindings;
use super::SqlTagNames;
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{
    Argument, BindingPattern, CallExpression, Expression, Program, Statement,
    VariableDeclarationKind,
};

#[derive(Default)]
pub(super) struct Shared {
    builders: FxHashSet<u32>,
    text: FxHashMap<u32, RecoveredSql>,
    operands: FxHashSet<u32>,
    direct: FxHashSet<u32>,
}

impl FragmentBindings {
    pub(in crate::embedded::tags) fn module_constants(
        &mut self,
        program: &Program<'_>,
        tags: &SqlTagNames,
    ) {
        for statement in &program.body {
            let Statement::VariableDeclaration(decl) = statement else {
                continue;
            };
            if decl.kind != VariableDeclarationKind::Const {
                continue;
            }
            for item in &decl.declarations {
                let (BindingPattern::BindingIdentifier(id), Some(init)) = (&item.id, &item.init)
                else {
                    continue;
                };
                if self.fresh(init, tags) {
                    self.shared.builders.insert(id.span.start);
                } else if matches!(init, Expression::TemplateLiteral(t) if t.expressions.is_empty())
                    || matches!(init, Expression::StringLiteral(_))
                {
                    if let Some(sql) = crate::embedded::unpublished_sql_text(init) {
                        self.shared.text.insert(
                            id.span.start,
                            RecoveredSql::literal(init, program.source_text, sql),
                        );
                    }
                }
            }
        }
    }

    fn fresh(&self, mut expr: &Expression<'_>, tags: &SqlTagNames) -> bool {
        while let Expression::CallExpression(call) = expr {
            let Expression::StaticMemberExpression(member) = &call.callee else {
                return false;
            };
            if member.property.name != "append" {
                return false;
            }
            expr = &member.object;
        }
        matches!(expr, Expression::TaggedTemplateExpression(t) if tags.parameterizes_all(&t.tag) && self.is_imported(&t.tag))
    }

    pub(super) fn append_operand(&mut self, call: &CallExpression<'_>, tags: &SqlTagNames) {
        if self.shared.builders.is_empty() {
            return;
        }
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return;
        };
        let [Argument::Identifier(id)] = call.arguments.as_slice() else {
            return;
        };
        // Both q.append(cols) and a chained append read cols without
        // mutating it. Only accept receivers known to be SQL builders.
        if member.property.name != "append" {
            return;
        }
        let mut root = &member.object;
        while let Expression::CallExpression(inner) = root {
            let Expression::StaticMemberExpression(link) = &inner.callee else {
                return;
            };
            if link.property.name != "append" {
                return;
            }
            root = &link.object;
        }
        if self.fresh(root, tags)
            || matches!(root, Expression::Identifier(name) if self.keys.contains(&(false,self.binding(name.name.as_str(),name.span.start))))
        {
            self.shared.operands.insert(id.span.start);
            // A statement variable has its own insertion-site projection.
            // Keep its diagnostics and suppressions on the append line.
            if matches!(member.object, Expression::Identifier(_)) {
                self.shared.direct.insert(id.span.start);
            }
        }
    }

    /// Any alias, export, mutation or other escape invalidates all captures,
    /// including reads in functions declared before that use.
    pub(super) fn finish_captures(&mut self) {
        for (at, decl) in &self.offsets {
            if at != decl && !self.shared.operands.contains(at) {
                self.shared.builders.remove(decl);
            }
        }
        self.shared.operands = Default::default();
    }

    pub(in crate::embedded) fn shared_builder(&self, at: u32) -> bool {
        !self.shared.direct.contains(&at)
            && self
                .offsets
                .get(&at)
                .is_some_and(|id| self.shared.builders.contains(id))
    }

    pub(in crate::embedded) fn module_text(&self, at: u32) -> Option<&RecoveredSql> {
        self.shared.text.get(self.offsets.get(&at)?)
    }
}
