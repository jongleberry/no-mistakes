use super::loaders::{is_node_module_specifier, LoaderOrigin};
use super::{Binding, KeyVisitor};
use oxc_ast::{
    ast::{
        BindingPattern, Declaration, ExportAllDeclaration, ExportDeclaration,
        ExportDefaultDeclaration, ExportDefaultDeclarationKind, ExportFromDeclaration,
        ExportNamedDeclaration, Expression, ModuleExportName,
    },
    AstKind,
};
use oxc_syntax::symbol::SymbolId;

impl<'a> KeyVisitor<'a, '_> {
    fn note_exported_loader(&mut self, origin: Option<LoaderOrigin>) {
        self.uses.dynamic_loader |= matches!(
            origin,
            Some(LoaderOrigin::Loader | LoaderOrigin::Factory | LoaderOrigin::ModuleNamespace)
        );
    }
    pub(super) fn export_declaration(&mut self, export: &ExportDeclaration<'a>) {
        if export.declaration.is_typescript_syntax() {
            return;
        }
        match &export.declaration {
            Declaration::FunctionDeclaration(function) => {
                if let Some(id) = &function.id {
                    self.export_binding(id.name.as_str(), id.symbol_id());
                }
            }
            Declaration::VariableDeclaration(variables) => {
                for variable in &variables.declarations {
                    if let BindingPattern::BindingIdentifier(id) = &variable.id {
                        self.export_binding(id.name.as_str(), id.symbol_id());
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn export_default(&mut self, export: &ExportDefaultDeclaration<'a>) {
        match &export.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                if let Some(id) = &function.id {
                    self.export_binding("default", id.symbol_id());
                }
            }
            ExportDefaultDeclarationKind::Identifier(identifier) => {
                self.escape_namespace(identifier);
                let loader = self
                    .loaders
                    .identifier_origin(self.bindings.semantic, identifier);
                self.note_exported_loader(loader);
                if let Some(symbol) = self.bindings.symbol(identifier) {
                    self.assets.reference(symbol, None, |_, _| None);
                    let binding = self
                        .bindings
                        .identifier(identifier)
                        .map_or_else(|| self.local_binding(symbol), |accessor| accessor.binding);
                    self.uses.exports.insert("default".to_owned(), binding);
                }
            }
            declaration => {
                if let Some(binding) = declaration
                    .as_expression()
                    .and_then(|expression| self.derived_binding(expression))
                {
                    self.uses.exports.insert("default".to_owned(), binding);
                }
            }
        }
    }

    fn export_binding(&mut self, exported: &str, symbol: SymbolId) {
        let loader = self.loaders.symbol_origin(self.bindings.semantic, symbol);
        self.note_exported_loader(loader);
        let binding = self.local_binding(symbol);
        self.uses.exports.insert(exported.to_owned(), binding);
    }

    fn local_binding(&self, symbol: SymbolId) -> Binding {
        if let AstKind::VariableDeclarator(variable) = self.bindings.declaration(symbol) {
            if let Some(binding) = variable
                .init
                .as_ref()
                .and_then(|init| self.derived_binding(init))
            {
                return binding;
            }
        }
        Binding::Local(symbol)
    }

    fn derived_binding(&self, expression: &Expression<'a>) -> Option<Binding> {
        let (origin, member) = self.bindings.derived_from(expression)?;
        let accessor = self.callee(origin)?;
        Some(Binding::Derived {
            origin: Box::new(accessor.binding),
            member,
        })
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
            self.assets.reference(symbol, None, |_, _| None);
            let binding =
                if let ModuleExportName::IdentifierReference(identifier) = &specifier.local {
                    self.escape_namespace(identifier);
                    let loader = self
                        .loaders
                        .identifier_origin(self.bindings.semantic, identifier);
                    self.note_exported_loader(loader);
                    let accessor = self.bindings.identifier(identifier);
                    if specifier.local.name() != specifier.exported.name() {
                        self.escape(accessor.clone());
                    }
                    accessor.map_or_else(|| self.local_binding(symbol), |accessor| accessor.binding)
                } else {
                    self.local_binding(symbol)
                };
            self.uses
                .exports
                .insert(specifier.exported.name().to_string(), binding);
        }
    }

    pub(super) fn export_all(&mut self, export: &ExportAllDeclaration<'a>) {
        let Some(source) = export.source.value.as_str() else {
            return;
        };
        self.assets.opaque_source(Some(source));
        if export.export_kind.is_type() {
            return;
        }
        self.uses.dynamic_loader |= is_node_module_specifier(source);
        if let Some(exported) = &export.exported {
            self.uses.exports.insert(
                exported.name().to_string(),
                Binding::Namespace(source.to_owned()),
            );
        } else {
            self.uses.star_exports.insert(source.to_owned());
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
            if is_node_module_specifier(source)
                && specifier.local.name().as_str() == "createRequire"
            {
                self.uses.dynamic_loader = true;
            }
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
