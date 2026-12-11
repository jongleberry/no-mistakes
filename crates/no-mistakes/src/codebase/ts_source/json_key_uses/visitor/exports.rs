use super::{Binding, KeyVisitor};
use oxc_ast::ast::*;
use std::collections::BTreeMap;

impl<'a> KeyVisitor<'a, '_> {
    pub(super) fn export_declaration(&mut self, export: &ExportDeclaration<'a>) {
        declaration(&mut self.uses.exports, &export.declaration);
    }

    pub(super) fn export_named(&mut self, export: &ExportNamedDeclaration<'a>) {
        for specifier in export
            .specifiers
            .iter()
            .filter(|s| !export.export_kind.is_type() && !s.export_kind.is_type())
        {
            let Some(symbol) = self.bindings.module_symbol(&specifier.local) else {
                continue;
            };
            self.assets.reference(symbol, None);
            let binding = self.bindings.local_export(&specifier.local, symbol);
            if let ModuleExportName::IdentifierReference(identifier) = &specifier.local {
                if specifier.local.name() != specifier.exported.name() {
                    self.escape(self.bindings.identifier(identifier));
                }
            }
            self.uses
                .exports
                .insert(specifier.exported.name().to_string(), binding);
        }
    }

    pub(super) fn export_from(&mut self, export: &ExportFromDeclaration<'a>) {
        let Some(source) = export.source.value.as_str() else {
            return;
        };
        self.assets.opaque_source(Some(source));
        for specifier in export
            .specifiers
            .iter()
            .filter(|s| !export.export_kind.is_type() && !s.export_kind.is_type())
        {
            let name = specifier.local.name().as_str();
            let binding = Binding::Import {
                source: source.to_owned(),
                name: name.to_owned(),
            };
            if specifier.local.name() != specifier.exported.name() {
                self.escape(self.bindings.configured(name, binding.clone()));
            }
            self.uses
                .exports
                .insert(specifier.exported.name().to_string(), binding);
        }
    }
}

fn declaration(exports: &mut BTreeMap<String, Binding>, declaration: &Declaration<'_>) {
    let mut record = |id: &BindingIdentifier<'_>| {
        exports.insert(id.name.to_string(), Binding::Local(id.symbol_id()));
    };
    match declaration {
        Declaration::FunctionDeclaration(function) => {
            if let Some(id) = &function.id {
                record(id);
            }
        }
        Declaration::VariableDeclaration(variables) => {
            for variable in &variables.declarations {
                if let BindingPattern::BindingIdentifier(id) = &variable.id {
                    record(id);
                }
            }
        }
        _ => {}
    }
}
