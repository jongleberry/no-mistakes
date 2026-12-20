//! What a type alias declares. A filtered list's alias names every member of
//! its source and the list itself may be written, so only a tuple answers.
use super::Module;
use crate::embedded::walk::closed_values::domains::export_trust::declared_literal_tuple;
use crate::embedded::walk::closed_values::domains::Program;
use oxc_ast::ast::{TSType, TSTypeQueryExprName};

impl Module<'_, '_> {
    pub(super) fn alias(
        &self,
        program: &Program<'_>,
        source: &str,
        ty: &TSType<'_>,
    ) -> Option<Vec<String>> {
        if let Some(values) = crate::embedded::walk::closed_values::types::inline_strings(ty) {
            return Some(values);
        }
        let TSType::TSIndexedAccessType(indexed) = ty else {
            return None;
        };
        if !matches!(indexed.index_type, TSType::TSNumberKeyword(_)) {
            return None;
        }
        let mut object = &indexed.object_type;
        while let TSType::TSParenthesizedType(inner) = object {
            object = &inner.type_annotation;
        }
        let TSType::TSTypeQuery(query) = object else {
            return None;
        };
        let TSTypeQueryExprName::IdentifierReference(name) = &query.expr_name else {
            return None;
        };
        let item = self.consts.get(name.name.as_str())?;
        if !declared_literal_tuple(item) {
            return None;
        }
        self.list(program, source, name.name.as_str())
    }
}
