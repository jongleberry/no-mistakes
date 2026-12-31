use super::super::{
    files, read_request_source, with_program, MaterializeContext, Path, PathBuf, Value,
};
use crate::integration_tests::test_config::{jest::ast, shared, shared_project_arrays as imports};
use oxc_ast::ast::{CallExpression, Expression, ImportDeclaration};
use oxc_ast_visit::{walk, Visit};

type Forward = (PathBuf, String);

// Use the Jest import resolver for both direct re-exports and calls to a local factory.
pub(super) fn read(
    ctx: &MaterializeContext<'_>,
    path: &Path,
    export: &str,
) -> Option<(bool, Vec<Value>, Option<Forward>)> {
    let source = read_request_source(path).ok()?;
    with_program(path, &source, |program, source| {
        let bindings = shared::top_level_object_bindings(program);
        let scope = ast::Scope::new(program, path, ctx.resolver, &Default::default());
        let reexport = imports::sourced_reexport(program, export)
            .or_else(|| imports::imported_reexport(program, export, &scope.imports, true));
        let mut factory_call = None;
        let forwarded = ast::exported_expression(program)
            .and_then(|expr| {
                let expr = shared::expression_value(expr, &bindings);
                scope
                    .resolve_local_import_with_bindings(expr, &bindings)
                    .or_else(|| {
                        let Expression::CallExpression(call) = expr else {
                            return None;
                        };
                        let target =
                            scope.resolve_local_import_with_bindings(&call.callee, &bindings)?;
                        factory_call = Some(call.span.start);
                        Some(target)
                    })
            })
            .or_else(|| {
                let import = reexport.as_ref()?;
                Some((
                    scope.resolve_specifier(&import.source)?,
                    import.imported.clone(),
                ))
            })
            .filter(|(module, _)| module.starts_with(ctx.root));
        let mut reader = Wrapper {
            bindings,
            factory_call,
            factories: scope
                .imports
                .into_iter()
                .filter(|(_, binding)| binding.imported == "createTransformer")
                .map(|(name, _)| name)
                .collect(),
            source,
            path,
            loads: reexport.is_some_and(|binding| {
                binding.source == "babel-jest"
                    && matches!(binding.imported.as_str(), "default" | "createTransformer")
            }),
            options: Vec::new(),
        };
        reader.visit_program(program);
        (reader.loads, reader.options, forwarded)
    })
    .ok()
}

struct Wrapper<'a> {
    bindings: std::collections::BTreeMap<String, &'a oxc_ast::ast::Expression<'a>>,
    source: &'a str,
    path: &'a Path,
    factory_call: Option<u32>,
    factories: std::collections::BTreeSet<String>,
    loads: bool,
    options: Vec<Value>,
}

impl<'a> Visit<'a> for Wrapper<'a> {
    fn visit_import_declaration(&mut self, node: &ImportDeclaration<'a>) {
        self.loads |= node.source.value == "babel-jest";
    }

    fn visit_call_expression(&mut self, node: &CallExpression<'a>) {
        let first = node.arguments.first().and_then(|a| a.as_expression());
        if node.callee.is_specific_id("require") {
            self.loads |= first.is_some_and(|v| {
                shared::optional_string(v, self.source).as_deref() == Some("babel-jest")
            });
        }
        let factory = match shared::expression_value(&node.callee, &self.bindings) {
            Expression::StaticMemberExpression(member) => {
                member.property.name == "createTransformer"
            }
            Expression::Identifier(id) => self.factories.contains(id.name.as_str()),
            _ => false,
        };
        if factory || self.factory_call == Some(node.span.start) {
            let option = first.map_or(Value::Null, |value| {
                super::super::transforms::literal(value, &self.bindings, self.source, self.path)
            });
            if !node.arguments.is_empty() && option.is_null() {
                files::unread(self.path);
            }
            self.options.push(option);
        }
        walk::walk_call_expression(self, node);
    }
}
