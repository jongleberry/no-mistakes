//! Interface shapes, so the identifier rule can read a member's declared type.
use super::ImportCollector;
use crate::extract::ValueType;
use crate::fx::fx_map;
use oxc_ast::ast::{TSInterfaceDeclaration, TSSignature};

impl ImportCollector {
    /// The members a module-level interface declares itself. One declared twice
    /// or with type parameters is not a single closed shape.
    pub(in crate::extract) fn note_interface_shape(
        &mut self,
        declaration: &TSInterfaceDeclaration<'_>,
    ) {
        if !self.collect_value_flow
            || !self.function_stack.is_empty()
            || self.type_local_stack.len() != 1
        {
            return;
        }
        let mut members = fx_map();
        for member in &declaration.body.body {
            let TSSignature::TSPropertySignature(property) = member else {
                continue;
            };
            if let (Some(key), Some(annotation)) = (
                crate::syntax_helpers::static_property_key_name(&property.key),
                &property.type_annotation,
            ) {
                let shape = self.annotation_shape(&annotation.type_annotation);
                members.insert(key.to_string(), shape);
            }
        }
        let shape = if declaration.type_parameters.is_some() {
            ValueType::Unknown
        } else {
            ValueType::Object(members)
        };
        self.value_flow
            .identifiers
            .interfaces
            .entry(declaration.id.name.to_string())
            .and_modify(|existing| *existing = ValueType::Unknown)
            .or_insert(shape);
    }
}
