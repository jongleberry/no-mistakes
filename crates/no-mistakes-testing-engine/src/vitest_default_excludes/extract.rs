use super::{spreads, Candidate, CollectedExcludes, SpreadImport};
use no_mistakes_ts_facts::ast::{js_literal, module_export_name};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    CallExpression, Expression, ImportDeclarationSpecifier, ObjectExpression, ObjectProperty,
    ObjectPropertyKind, Program, Statement,
};
use oxc_ast_visit::Visit;
use oxc_semantic::{Semantic, SymbolId};
use rustc_hash::{FxHashMap, FxHashSet};

pub fn collect_prepared<'a>(
    program: &'a Program<'a>,
    source: &str,
    semantic: &Semantic<'a>,
    selected: bool,
) -> CollectedExcludes {
    let imports = VitestImports::collect(program, semantic);
    let exports = spreads::exports(program, &imports, source);
    if !selected {
        return CollectedExcludes {
            exports,
            ..Default::default()
        };
    }
    let default_export = collect_default_export(program, source, &imports);
    let mut visitor = TestLiteralVisitor {
        imports: &imports,
        source,
        arrays: Vec::new(),
    };
    visitor.visit_program(program);
    CollectedExcludes {
        default_export,
        test_literals: visitor.arrays,
        exports,
    }
}

fn collect_default_export<'ast>(
    program: &'ast Program<'ast>,
    source: &str,
    imports: &VitestImports<'_, 'ast>,
) -> Vec<Candidate> {
    let Some(root) = program.body.iter().find_map(|statement| {
        let Statement::ExportDefaultDeclaration(export) = statement else {
            return None;
        };
        imports.config_object(export.declaration.as_expression()?)
    }) else {
        return Vec::new();
    };
    let mut arrays = vec![imports.project(root, source)];
    let Some(test) = property(root, "test").and_then(|prop| literal_object(&prop.value)) else {
        return arrays;
    };
    if let Some(projects) =
        property(test, "projects").and_then(|prop| match unwrap_ts_wrappers(&prop.value) {
            Expression::ArrayExpression(array) => Some(array),
            _ => None,
        })
    {
        arrays.extend(projects.elements.iter().filter_map(|entry| {
            let project = imports.config_object(entry.as_expression()?)?;
            Some(imports.project(project, source))
        }));
    }
    arrays
}

struct TestLiteralVisitor<'a, 'ast> {
    imports: &'a VitestImports<'a, 'ast>,
    source: &'a str,
    arrays: Vec<Candidate>,
}

impl<'a> Visit<'a> for TestLiteralVisitor<'_, 'a> {
    fn enter_node(&mut self, kind: oxc_ast::AstKind<'a>) {
        let oxc_ast::AstKind::ObjectExpression(object) = kind else {
            return;
        };
        if object.properties.iter().any(|prop| {
            matches!(prop, ObjectPropertyKind::ObjectProperty(p)
                if p.key.static_name().is_some_and(|name| name == "test"))
        }) {
            self.arrays.push(self.imports.project(object, self.source));
        }
    }
}

pub(super) fn property<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
) -> Option<&'a ObjectProperty<'a>> {
    for property in object.properties.iter().rev() {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                if property.key.static_name()? == name {
                    return Some(property);
                }
            }
            ObjectPropertyKind::MethodProperty(property) => {
                if property.key.static_name()? == name {
                    return None;
                }
            }
            // A later spread or dynamic key can replace the property being queried.
            ObjectPropertyKind::SpreadProperty(_) => return None,
        }
    }
    None
}

pub(super) fn literal_object<'a>(
    expression: &'a Expression<'a>,
) -> Option<&'a ObjectExpression<'a>> {
    match unwrap_ts_wrappers(expression) {
        Expression::ObjectExpression(object) => Some(object),
        _ => None,
    }
}

pub(super) struct VitestImports<'a, 'ast> {
    pub(super) semantic: &'a Semantic<'ast>,
    wrappers: FxHashSet<SymbolId>,
    pub(super) defaults: FxHashSet<SymbolId>,
    pub(super) relative: FxHashMap<SymbolId, SpreadImport>,
}

impl<'a, 'ast> VitestImports<'a, 'ast> {
    fn collect(program: &'ast Program<'ast>, semantic: &'a Semantic<'ast>) -> Self {
        let mut imports = Self {
            semantic,
            wrappers: FxHashSet::default(),
            defaults: FxHashSet::default(),
            relative: spreads::relative_imports(program),
        };
        for statement in &program.body {
            let Statement::ImportDeclaration(import) = statement else {
                continue;
            };
            if import.import_kind.is_type()
                || js_literal(&import.source).as_ref() != "vitest/config"
            {
                continue;
            }
            for specifier in import.specifiers.iter().flatten() {
                let ImportDeclarationSpecifier::ImportSpecifier(binding) = specifier else {
                    continue;
                };
                if binding.import_kind.is_type() {
                    continue;
                }
                let Some(symbol) = binding.local.symbol_id.get() else {
                    continue;
                };
                match module_export_name(&binding.imported).as_ref() {
                    "defineConfig" | "defineProject" => {
                        imports.wrappers.insert(symbol);
                    }
                    "configDefaults" => {
                        imports.defaults.insert(symbol);
                    }
                    _ => {}
                }
            }
        }
        imports
    }

    fn config_object(
        &self,
        expression: &'ast Expression<'ast>,
    ) -> Option<&'ast ObjectExpression<'ast>> {
        match unwrap_ts_wrappers(expression) {
            Expression::ObjectExpression(object) => Some(object),
            Expression::CallExpression(call) => self.wrapped_object(call),
            _ => None,
        }
    }

    fn wrapped_object(
        &self,
        call: &'ast CallExpression<'ast>,
    ) -> Option<&'ast ObjectExpression<'ast>> {
        let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        let [arg] = call.arguments.as_slice() else {
            return None;
        };
        if call.optional || !self.is_import(callee, &self.wrappers) {
            return None;
        }
        literal_object(arg.as_expression()?)
    }
}
