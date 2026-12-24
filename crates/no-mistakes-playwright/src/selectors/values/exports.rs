use super::expression::unwrap;
use super::{Access, FileValues, Resolver};
use crate::facts::static_exports::{StaticExport, StaticExportValues};
use oxc_ast::ast::{
    BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression, ModuleExportName,
    Statement, VariableDeclaration, VariableDeclarationKind,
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
                        let export = StaticExport {
                            returns: resolver.fresh().returns(function),
                            ..Default::default()
                        };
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
                let export = match &export.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(function) => StaticExport {
                        returns: resolver.fresh().returns(function),
                        ..Default::default()
                    },
                    declaration => declaration
                        .as_expression()
                        .map_or_else(StaticExport::default, |value| resolver.export_value(value)),
                };
                facts.insert("default", export);
            }
            _ => {}
        }
    }
    facts
}

impl<'a> Resolver<'_, 'a> {
    fn export_variables(
        &mut self,
        variable: &VariableDeclaration<'a>,
        facts: &mut StaticExportValues,
    ) {
        for declarator in &variable.declarations {
            let (BindingPattern::BindingIdentifier(id), Some(init)) =
                (&declarator.id, &declarator.init)
            else {
                continue;
            };
            let mut export = self.export_value(init);
            // A later write can take a value back, and so can one through the
            // name of an object. Seeing writes needs symbols, so only a value
            // that gave a string asks.
            let changeable = variable.kind != VariableDeclarationKind::Const
                || matches!(
                    unwrap(init),
                    Expression::ObjectExpression(_) | Expression::Identifier(_)
                );
            if changeable && !export.is_empty() {
                self.file.semantic();
                if let Some(symbol) = id.symbol_id.get() {
                    let writes = self.file.writes(symbol);
                    if !writes.assigned.is_empty() {
                        export = self.export_symbol(symbol);
                    } else if writes.member {
                        export.members.clear();
                    }
                }
            }
            facts.insert(&id.name, export);
        }
    }

    fn export_symbol(&mut self, symbol: SymbolId) -> StaticExport {
        let value = self.fresh().symbol(symbol, &Access::Value);
        let returns = self.fresh().symbol(symbol, &Access::Call);
        let (members, all_members) = self.fresh().export_members(symbol);
        StaticExport {
            value,
            members,
            all_members,
            returns,
        }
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
                let (members, all_members) = self.fresh().literal_members(object);
                StaticExport {
                    members,
                    all_members,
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
