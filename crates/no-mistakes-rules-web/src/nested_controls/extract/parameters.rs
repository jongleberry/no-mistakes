//! A declared scalar parameter describes its input. An assertion on an
//! arbitrary expression does not, and assignments can replace the input.

use super::Collector;
use no_mistakes_core::{ast::property_key_name, fx::FxHashMap};
use oxc_ast::ast::{BindingPattern, FormalParameter, TSSignature, TSType};
use oxc_semantic::SymbolId;

pub(super) fn scalar(ty: &TSType<'_>) -> bool {
    match ty {
        TSType::TSStringKeyword(_)
        | TSType::TSNumberKeyword(_)
        | TSType::TSBooleanKeyword(_)
        | TSType::TSNullKeyword(_)
        | TSType::TSUndefinedKeyword(_)
        | TSType::TSLiteralType(_) => true,
        TSType::TSUnionType(u) => u.types.iter().all(scalar),
        _ => false,
    }
}

impl Collector<'_, '_, '_> {
    pub(super) fn parameter(&mut self, param: &FormalParameter<'_>) {
        let Some(annotation) = &param.type_annotation else {
            return;
        };
        if param.initializer.is_none() {
            self.bind_parameter(&param.pattern, &annotation.type_annotation);
        }
    }

    fn bind_parameter(&mut self, pattern: &BindingPattern<'_>, ty: &TSType<'_>) {
        if scalar(ty) {
            if let BindingPattern::BindingIdentifier(id) = pattern {
                if self.stable_parameter(id.symbol_id()) {
                    self.primitives.insert(id.symbol_id());
                }
            }
            return;
        }
        let TSType::TSTypeLiteral(record) = ty else {
            return;
        };
        let mut fields = FxHashMap::default();
        for (key, field) in record.members.iter().filter_map(field_type) {
            if key != "children" {
                fields
                    .entry(key)
                    .and_modify(|ty| *ty = None)
                    .or_insert(Some(field));
            }
        }
        match pattern {
            BindingPattern::BindingIdentifier(id)
                if self.stable_parameter(id.symbol_id())
                    && self
                        .scoping
                        .get_resolved_reference_ids(id.symbol_id())
                        .len()
                        == 1 =>
            {
                // A second read could hand the object to a writer.
                for (name, ty) in fields {
                    if ty.is_some_and(scalar) {
                        self.fields.entry(id.symbol_id()).or_default().insert(name);
                    }
                }
            }
            BindingPattern::ObjectPattern(obj) => {
                for prop in &obj.properties {
                    if prop.key.as_expression().is_some() {
                        continue;
                    }
                    if let Some(name) = property_key_name(&prop.key) {
                        if let Some(Some(field)) = fields.get(name.as_ref()) {
                            self.bind_parameter(&prop.value, field);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn stable_parameter(&self, id: SymbolId) -> bool {
        !self.scoping.symbol_is_mutated(id) && self.scoping.symbol_redeclarations(id).is_empty()
    }
}

fn field_type<'s, 'a>(field: &'s TSSignature<'a>) -> Option<(String, &'s TSType<'a>)> {
    let TSSignature::TSPropertySignature(prop) = field else {
        return None;
    };
    if prop.key.as_expression().is_some() {
        return None;
    }
    Some((
        property_key_name(&prop.key)?.to_string(),
        &prop.type_annotation.as_ref()?.type_annotation,
    ))
}
