use super::Label;
use crate::extract_helpers::static_string;
use crate::extract_job_id::referenced_symbol;
use crate::extract_visitor::{ProcessorBindings, QueueVisitor};
use oxc_ast::ast::Expression;
use oxc_ast::ast_kind::AstKind;

impl<'a> ProcessorBindings<'a> {
    pub(crate) fn note_enum(&mut self, kind: AstKind<'a>) {
        if let AstKind::TSEnumDeclaration(decl) = kind {
            if let Some(symbol) = decl.id.symbol_id.get() {
                self.enums.insert(symbol, decl);
            }
        }
    }
}

pub(super) fn label(
    visitor: &mut QueueVisitor<'_>,
    member: &oxc_ast::ast::StaticMemberExpression<'_>,
) -> Option<Label> {
    let Expression::Identifier(id) = member.object.get_inner_expression() else {
        return None;
    };
    let symbol = referenced_symbol(visitor, id)?;
    let key = member.property.name.as_str();
    let local = id.name.as_str();
    if !visitor.wrapper_mutations.stable_import(local) {
        return None;
    }
    if crate::extract_job_id::is_imported_callee(visitor, &member.object) {
        let pair = (local.to_string(), key.to_string());
        visitor.facts.case_members.insert(pair.clone(), None);
        return Some(Label::Member(pair));
    }
    let bindings = &visitor.processor_consts;
    if let Some(decl) = bindings.enums.get(&symbol) {
        let item = decl
            .body
            .members
            .iter()
            .find(|m| m.id.static_name() == key)?;
        return static_string(item.initializer.as_ref()?.get_inner_expression())
            .map(Label::Literal);
    }
    let binding = visitor
        .object_bindings
        .lookup(id.name.as_str(), id.span.start)?;
    if visitor.object_bindings.is_mutated(binding.resolve_at) {
        return None;
    }
    let Expression::ObjectExpression(object) = bindings.values.get(&symbol)? else {
        return None;
    };
    let init = crate::enqueue_wrapper::closed_property(object, key)??;
    static_string(init.get_inner_expression()).map(Label::Literal)
}
