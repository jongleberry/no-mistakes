use super::expression::unwrap;
use super::origin::evaluated;
use super::{Access, FileValues, Resolver, StaticValue};
use crate::facts::static_exports::{StaticExport, StaticExportValues};
use oxc_ast::ast::{
    BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression, Function,
    ModuleExportName, Statement, VariableDeclaration, VariableDeclarationKind,
};
use oxc_syntax::symbol::SymbolId;

/// What each export of one file is worth to an importer. Imports of this file
/// are not followed.
pub fn collect_static_export_values(file: &FileValues<'_>) -> StaticExportValues {
    let nothing = |_: &str, _: &str, _: &Access| Vec::new();
    let mut resolver = Resolver::new(file, &nothing);
    let mut facts = StaticExportValues::default();
    for statement in &file.program.body {
        match statement {
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(variable) => {
                    resolver.export_variables(variable, &mut facts);
                }
                Declaration::FunctionDeclaration(function) => {
                    if let Some(id) = &function.id {
                        let export = resolver.export_function(function, id.span.start);
                        facts.insert(&id.name, export);
                    }
                }
                _ => {}
            },
            // `export { LATER }` and `export { LATER as other }`.
            Statement::ExportNamedDeclaration(export) => {
                for specifier in &export.specifiers {
                    let ModuleExportName::IdentifierReference(local) = &specifier.local else {
                        continue;
                    };
                    let scoping = file.semantic().scoping();
                    let symbol = local
                        .reference_id
                        .get()
                        .and_then(|reference| scoping.get_reference(reference).symbol_id());
                    if let Some(symbol) = symbol {
                        let export = resolver.export_symbol(symbol);
                        facts.insert(&crate::ast::module_export_name(&specifier.exported), export);
                    }
                }
            }
            Statement::ExportDefaultDeclaration(export) => {
                // The binding of an unnamed default export.
                let offset = export.span.start;
                let export = match &export.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                        let offset = function.id.as_ref().map_or(offset, |id| id.span.start);
                        resolver.export_function(function, offset)
                    }
                    declaration => {
                        declaration
                            .as_expression()
                            .map_or_else(StaticExport::default, |value| {
                                let mut export = resolver.export_value(value);
                                // `export default NAME` keeps the name of `NAME`.
                                if !matches!(unwrap(value), Expression::Identifier(_)) {
                                    resolver.name_results(&mut export, offset);
                                }
                                export
                            })
                    }
                };
                facts.insert("default", export);
            }
            _ => {}
        }
    }
    facts
}

fn name(export: &mut StaticExport, binding: &str) {
    if !export.members.is_empty() {
        export.map_binding = Some(binding.to_owned());
    }
    for values in [&mut export.returns, &mut export.all_members] {
        evaluated(values, binding, |_| binding.to_string());
    }
}

impl<'a> Resolver<'_, 'a> {
    fn export_function(&mut self, function: &Function<'a>, offset: u32) -> StaticExport {
        let mut export = StaticExport {
            returns: self.fresh().returns(function),
            ..Default::default()
        };
        self.name_results(&mut export, offset);
        export
    }

    /// Says which function or map several strings came from, so that an
    /// importer tells them from the same strings of another. The function is
    /// also the site until the importer says where it evaluated them.
    fn name_results(&self, export: &mut StaticExport, offset: u32) {
        name(export, &self.file.place(offset));
    }

    fn export_variables(
        &mut self,
        variable: &VariableDeclaration<'a>,
        facts: &mut StaticExportValues,
    ) {
        for declarator in &variable.declarations {
            let BindingPattern::BindingIdentifier(id) = &declarator.id else {
                self.file.semantic();
                for id in declarator.id.get_binding_identifiers() {
                    if let Some(symbol) = id.symbol_id.get() {
                        facts.insert(&id.name, self.export_symbol(symbol));
                    }
                }
                continue;
            };
            let init = declarator.init.as_ref();
            let mut export =
                init.map_or_else(StaticExport::default, |init| self.export_value(init));
            // A later write can add a value or take one back, and so can one
            // through the name of an object. Seeing writes needs symbols, so a
            // `const` asks only when its value gave a string.
            let object_or_name = init.is_some_and(|init| {
                matches!(
                    unwrap(init),
                    Expression::ObjectExpression(_) | Expression::Identifier(_)
                )
            });
            let rebindable = variable.kind != VariableDeclarationKind::Const;
            if rebindable || (object_or_name && !export.is_empty()) {
                self.file.semantic();
                if let Some(symbol) = id.symbol_id.get() {
                    let writes = self.file.writes(symbol);
                    if !writes.assigned.is_empty() || writes.member || writes.escaped {
                        export = self.export_symbol(symbol);
                    }
                }
            }
            // `export const A = B` keeps the name of `B`.
            if !init.is_some_and(|init| matches!(unwrap(init), Expression::Identifier(_))) {
                self.name_results(&mut export, id.span.start);
            }
            facts.insert(&id.name, export);
        }
    }

    fn export_symbol(&mut self, symbol: SymbolId) -> StaticExport {
        let value = self.fresh().symbol(symbol, &Access::Value);
        let returns: Vec<StaticValue> = self.fresh().symbol(symbol, &Access::Call);
        let members = self.fresh().export_members(symbol);
        let mut export = StaticExport {
            map_binding: None,
            value,
            members: members.named,
            all_members: members.all,
            has_accessor: members.has_accessor,
            returns,
        };
        // Nothing is followed into another file, so a re-export has no values.
        if let Some(binding) = self.declared(symbol) {
            name(&mut export, &binding);
        }
        export
    }

    fn export_value(&mut self, value: &Expression<'a>) -> StaticExport {
        match unwrap(value) {
            Expression::Identifier(identifier) => {
                let scoping = self.file.semantic().scoping();
                identifier
                    .reference_id
                    .get()
                    .and_then(|reference| scoping.get_reference(reference).symbol_id())
                    .map_or_else(StaticExport::default, |symbol| self.export_symbol(symbol))
            }
            Expression::ObjectExpression(object) => {
                let members = self.fresh().literal_members(object, &Default::default());
                StaticExport {
                    members: members.named,
                    all_members: members.all,
                    has_accessor: members.has_accessor,
                    ..Default::default()
                }
            }
            _ => StaticExport {
                value: self.fresh().expression(value, &Access::Value),
                returns: self.fresh().expression(value, &Access::Call),
                ..Default::default()
            },
        }
    }
}
