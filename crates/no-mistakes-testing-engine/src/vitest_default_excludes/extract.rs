use super::{spreads, Candidate, CollectedExcludes, SpreadImport};
use no_mistakes_ts_facts::ast::{js_literal, module_export_name};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    CallExpression, Expression, ImportDeclarationSpecifier, ObjectExpression, ObjectPropertyKind,
    Program, Statement,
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
    let mut visitor = TestLiteralVisitor {
        imports: &imports,
        source,
        arrays: Vec::new(),
    };
    visitor.visit_program(program);
    let default_export = collect_default_export(program, source, &imports, &mut visitor.arrays);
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
    literals: &mut Vec<Candidate>,
) -> Vec<Candidate> {
    let Some(root) = program.body.iter().find_map(|statement| {
        let Statement::ExportDefaultDeclaration(export) = statement else {
            return None;
        };
        imports.config_object(export.declaration.as_expression()?)
    }) else {
        return Vec::new();
    };
    let projects = imports.inline_projects(root, source);
    // File mode already visits local project literals, but the imported
    // project array can live outside the selected files.
    if let Some(imported) = projects.imported_tail() {
        literals.push(imported);
    }
    vec![imports.project(root, source), projects]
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
        let explicit = object.properties.iter().any(|prop| {
            matches!(prop, ObjectPropertyKind::ObjectProperty(p)
                if p.key.static_name().is_some_and(|name| name == "test"))
        });
        if explicit
            || object
                .properties
                .iter()
                .any(|prop| matches!(prop, ObjectPropertyKind::SpreadProperty(_)))
        {
            let candidate = self.imports.project(object, self.source);
            // Local project literals are visited at their definition already.
            if explicit {
                self.arrays.push(candidate);
            } else if let Some(imported) = candidate.imported_tail() {
                self.arrays.push(imported);
            }
        }
    }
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

    pub(super) fn config_object(
        &self,
        expression: &'ast Expression<'ast>,
    ) -> Option<&'ast ObjectExpression<'ast>> {
        match unwrap_ts_wrappers(expression) {
            Expression::ObjectExpression(object) => Some(object),
            Expression::CallExpression(call) => self.wrapped_object(call),
            _ => None,
        }
    }

    pub(super) fn wrapped_object(
        &self,
        call: &'ast CallExpression<'ast>,
    ) -> Option<&'ast ObjectExpression<'ast>> {
        self.wrapper_argument(call).and_then(literal_object)
    }

    pub(super) fn wrapper_argument(
        &self,
        call: &'ast CallExpression<'ast>,
    ) -> Option<&'ast Expression<'ast>> {
        let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        let [arg] = call.arguments.as_slice() else {
            return None;
        };
        if call.optional || !self.is_import(callee, &self.wrappers) {
            return None;
        }
        arg.as_expression()
    }
}
