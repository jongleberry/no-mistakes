//! Interface shapes, so the identifier rule can read a member's declared type.
use super::ImportCollector;
use crate::extract::{ExportedBinding, ValueType};
use crate::fx::fx_map;
use oxc_ast::ast::{
    BindingPattern, ExportDefaultDeclaration, ExportDefaultDeclarationKind, FormalParameter,
    TSEnumDeclaration, TSInterfaceDeclaration, TSSignature, TSTypeName,
};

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
        let name = declaration.id.name.to_string();
        let mut duplicate = false;
        self.value_flow
            .identifiers
            .interfaces
            .entry(name.clone())
            .and_modify(|existing| {
                *existing = ValueType::Unknown;
                duplicate = true;
            })
            .or_insert(shape);
        if duplicate || declaration.type_parameters.is_some() {
            self.value_flow.identifiers.interface_extends.remove(&name);
        } else {
            let bases: Vec<_> = declaration
                .extends
                .iter()
                .filter(|heritage| heritage.type_arguments.is_none())
                .filter_map(|heritage| match &heritage.type_name {
                    TSTypeName::IdentifierReference(id) => Some(id.name.to_string()),
                    _ => None,
                })
                .collect();
            if !bases.is_empty() {
                self.value_flow
                    .identifiers
                    .interface_extends
                    .insert(name.clone(), bases);
            }
        }
        if self.export_depth > 0 {
            self.export_interface(&name, &name);
        }
    }

    /// Module-level string enums have a finite set of string literal values.
    pub(in crate::extract) fn note_enum_shape(&mut self, declaration: &TSEnumDeclaration<'_>) {
        if !self.collect_value_flow
            || !self.function_stack.is_empty()
            || self.type_local_stack.len() != 1
        {
            return;
        }
        let all_strings = !declaration.body.members.is_empty()
            && declaration.body.members.iter().all(|member| {
                member
                    .initializer
                    .as_ref()
                    .and_then(super::literal_string)
                    .is_some()
            });
        let shape = if all_strings {
            ValueType::FiniteStringLiterals
        } else {
            ValueType::Unknown
        };
        let name = declaration.id.name.to_string();
        self.value_flow
            .identifiers
            .interfaces
            .entry(name.clone())
            .and_modify(|existing| *existing = ValueType::Unknown)
            .or_insert(shape);
        if self.export_depth > 0 {
            self.export_interface(&name, &name);
        }
    }

    /// `export default interface Name`, and `export default Name` of a type,
    /// are imported as the default type.
    pub(in crate::extract) fn note_default_type_export(
        &mut self,
        export: &ExportDefaultDeclaration<'_>,
    ) {
        if !self.collect_value_flow {
            return;
        }
        match &export.declaration {
            ExportDefaultDeclarationKind::TSInterfaceDeclaration(declaration) => {
                // The default export is walked in a scope of its own, where
                // the shape would not be a module-level one.
                self.note_interface_shape(declaration);
                self.export_interface(&declaration.id.name, "default");
            }
            // A value name resolves to no type, so it needs no filter.
            ExportDefaultDeclarationKind::Identifier(identifier) => {
                self.export_interface(&identifier.name, "default");
            }
            _ => {}
        }
    }

    /// The annotation a destructured object parameter's bindings are members of.
    pub(in crate::extract) fn note_pattern_type(
        &mut self,
        first: usize,
        param: &FormalParameter<'_>,
    ) {
        if !matches!(param.pattern, BindingPattern::ObjectPattern(_)) {
            return;
        }
        let Some(shape) = self.parameter_type_reference(param) else {
            return;
        };
        for parameter in &self.value_flow.parameters[first..] {
            let types = &mut self.value_flow.identifiers.pattern_types;
            let names = types.entry(parameter.scope).or_default();
            names.insert(parameter.name.clone(), shape.clone());
        }
    }

    fn export_interface(&mut self, local: &str, exported: &str) {
        let exports = &mut self.value_flow.identifiers.interface_exports;
        exports.push(ExportedBinding {
            specifier: None,
            local: local.to_string(),
            exported: exported.to_string(),
        });
    }
}
