use super::expression::unwrap;
use super::{Access, FileValues, Resolver};
use crate::facts::static_exports::{StaticExport, StaticExportValues};
use oxc_ast::ast::{
    BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression, ModuleExportName,
    ObjectPropertyKind, Statement, VariableDeclaration, VariableDeclarationKind,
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
                            returns: resolver.returns(function),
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
                        returns: resolver.returns(function),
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
            // Only a later write can take a value back, and seeing writes needs symbols.
            let changeable =
                variable.kind != VariableDeclarationKind::Const || !export.all_members.is_empty();
            if changeable && !export.is_empty() {
                self.file.semantic();
                if let Some(symbol) = id.symbol_id.get() {
                    export = self.export_symbol(symbol);
                }
            }
            facts.insert(&id.name, export);
        }
    }

    fn export_symbol(&mut self, symbol: SymbolId) -> StaticExport {
        let keys = self.symbol_keys(symbol, 0);
        StaticExport {
            value: self.symbol(symbol, &Access::Value),
            members: keys
                .into_iter()
                .map(|key| {
                    let values = self.symbol(symbol, &Access::Member(key.clone()));
                    (key, values)
                })
                .collect(),
            all_members: self.symbol(symbol, &Access::Members),
            returns: self.symbol(symbol, &Access::Call),
        }
    }

    fn export_value(&mut self, value: &Expression<'a>) -> StaticExport {
        if let Expression::Identifier(identifier) = unwrap(value) {
            self.file.semantic();
            let scoping = self.file.semantic().scoping();
            return identifier
                .reference_id
                .get()
                .and_then(|reference| scoping.get_reference(reference).symbol_id())
                .map_or_else(StaticExport::default, |symbol| self.export_symbol(symbol));
        }
        StaticExport {
            value: self.expression(value, &Access::Value),
            members: object_keys(value)
                .into_iter()
                .map(|key| {
                    let values = self.expression(value, &Access::Member(key.clone()));
                    (key, values)
                })
                .collect(),
            all_members: self.expression(value, &Access::Members),
            returns: self.expression(value, &Access::Call),
        }
    }

    /// Keys of the object behind a name, following `const A = B`.
    fn symbol_keys(&self, symbol: SymbolId, depth: usize) -> Vec<String> {
        let semantic = self.file.semantic();
        let declaration = semantic.scoping().symbol_declaration(symbol);
        let Some(init) = self.initializer(declaration, symbol).map(unwrap) else {
            return Vec::new();
        };
        match init {
            Expression::Identifier(identifier) if depth < 8 => identifier
                .reference_id
                .get()
                .and_then(|reference| semantic.scoping().get_reference(reference).symbol_id())
                .map_or_else(Vec::new, |next| self.symbol_keys(next, depth + 1)),
            _ => object_keys(init),
        }
    }
}

fn object_keys(value: &Expression<'_>) -> Vec<String> {
    let Expression::ObjectExpression(object) = unwrap(value) else {
        return Vec::new();
    };
    object
        .properties
        .iter()
        .filter_map(|property| match property {
            ObjectPropertyKind::ObjectProperty(property) => property.key.static_name(),
            _ => None,
        })
        .filter_map(|name| name.as_str().map(str::to_string))
        .collect()
}
