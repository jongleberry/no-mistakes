//! Recognize only hoisted, literal Vitest replacement factories. The result
//! is a value, so ordinary module exports cannot identify these callers.
use super::{bindings::module_symbol, Collector, FxHashSet};
use no_mistakes_core::ast::{js_literal, module_export_name, property_key_name};
use no_mistakes_core::codebase::ts_source::facts::cross_module::jsx::direct_jsx_reads;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Expression, ImportDeclarationSpecifier, ObjectExpression,
    ObjectPropertyKind, Program, Statement,
};
use oxc_ast::AstKind;
use oxc_semantic::SymbolId;

impl Collector<'_, '_, '_> {
    pub(super) fn mock_factory(&mut self, statement: &Statement<'_>) {
        let Statement::ExpressionStatement(statement) = statement else {
            return;
        };
        let Expression::CallExpression(call) = &statement.expression else {
            return;
        };
        if !self.vitest_mock(call) {
            return;
        }
        let [first, second] = call.arguments.as_slice() else {
            return;
        };
        let Some(Expression::ImportExpression(load)) = first.as_expression() else {
            return;
        };
        let Expression::StringLiteral(source) = &load.source else {
            return;
        };
        let Some(Expression::ArrowFunctionExpression(factory)) = second.as_expression() else {
            return;
        };
        if load.options.is_some()
            || load.phase.is_some()
            || factory.r#async
            || !factory.params.items.is_empty()
            || factory.params.rest.is_some()
        {
            return;
        }
        let Some(Expression::ObjectExpression(object)) = factory
            .get_expression()
            .map(Expression::get_inner_expression)
        else {
            return;
        };
        if let Some(bindings) = replacements(object) {
            for (binding, name) in bindings {
                if !self.scoping.symbol_is_mutated(binding)
                    && self.scoping.symbol_redeclarations(binding).is_empty()
                    && !self.scoping.root_scope_flags().contains_direct_eval()
                {
                    self.mocks
                        .insert(binding, (js_literal(source).into_owned(), name));
                }
            }
        }
    }

    fn vitest_mock(&self, call: &CallExpression<'_>) -> bool {
        let Expression::StaticMemberExpression(method) = &call.callee else {
            return false;
        };
        if call.optional || method.optional || method.property.name != "mock" {
            return false;
        }
        let Expression::Identifier(api) = &method.object else {
            return false;
        };
        let Some(id) = module_symbol(self.scoping, api) else {
            return false;
        };
        let decl = self.scoping.symbol_declaration(id);
        let AstKind::ImportSpecifier(spec) = self.nodes.kind(decl) else {
            return false;
        };
        let AstKind::ImportDeclaration(import) = self.nodes.parent_kind(decl) else {
            return false;
        };
        !spec.import_kind.is_type()
            && !import.import_kind.is_type()
            && js_literal(&import.source) == "vitest"
            && matches!(api.name.as_str(), "vi" | "vitest")
            && module_export_name(&spec.imported) == api.name.as_str()
    }

    pub(super) fn import_reads(&mut self, program: &Program<'_>) {
        for statement in &program.body {
            let Statement::ImportDeclaration(import) = statement else {
                continue;
            };
            if import.import_kind.is_type() {
                continue;
            }
            let source = js_literal(&import.source);
            for specifier in import.specifiers.iter().flatten() {
                let (local, imported) = match specifier {
                    ImportDeclarationSpecifier::ImportSpecifier(named) => {
                        if named.import_kind.is_type() {
                            continue;
                        }
                        (&named.local, module_export_name(&named.imported))
                    }
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                        (&default.local, "default".into())
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => {
                        (&namespace.local, "*".into())
                    }
                };
                let count = local
                    .symbol_id
                    .get()
                    .filter(|id| self.scoping.symbol_flags(*id).is_import())
                    .and_then(|id| direct_jsx_reads(self.scoping, self.nodes, id, false));
                if count == Some(0) {
                    continue;
                }
                let reads = self
                    .facts
                    .jsx_reads
                    .entry(super::Target::Import(
                        source.as_ref().to_owned(),
                        imported.into_owned(),
                    ))
                    .or_insert(Some(0));
                *reads = reads.zip(count).map(|(a, b)| a + b);
            }
        }
    }
}

fn replacements(object: &ObjectExpression<'_>) -> Option<Vec<(SymbolId, String)>> {
    let mut seen = FxHashSet::default();
    let mut result = Vec::new();
    for prop in &object.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = prop else {
            return None;
        };
        let name = property_key_name(&prop.key)?;
        if prop.key.is_computed() || !seen.insert(name.clone()) {
            return None;
        }
        let Expression::ArrowFunctionExpression(component) = prop.value.get_inner_expression()
        else {
            continue;
        };
        let [param] = component.params.items.as_slice() else {
            continue;
        };
        let BindingPattern::ObjectPattern(pattern) = &param.pattern else {
            continue;
        };
        if param.initializer.is_some() || component.params.rest.is_some() {
            continue;
        }
        for field in &pattern.properties {
            if !field.key.is_computed()
                && property_key_name(&field.key).as_deref() == Some("children")
            {
                if let BindingPattern::BindingIdentifier(id) = &field.value {
                    result.push((id.symbol_id(), name.to_string()));
                }
            }
        }
    }
    Some(result)
}
