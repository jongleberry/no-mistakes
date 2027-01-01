use super::super::{
    files, read_request_source, with_program, MaterializeContext, Path, PathBuf, Value,
};
use crate::integration_tests::test_config::{jest::ast, shared, shared_project_arrays as imports};
use oxc_ast::ast::{CallExpression, Expression, ImportDeclaration};
use oxc_ast_visit::{walk, Visit};

pub(super) enum Source {
    Babel,
    OtherPackage,
    Unknown(PathBuf),
    Unreadable(PathBuf),
}

// Use the Jest import resolver for both direct re-exports and calls to a local factory.
pub(super) fn read(
    ctx: &MaterializeContext<'_>,
    path: &Path,
    export: &str,
    seen: &mut std::collections::BTreeSet<PathBuf>,
) -> Option<(Source, Vec<Value>)> {
    if seen.len() >= 32 || !seen.insert(path.to_owned()) {
        return None;
    }
    let source = read_request_source(path).ok()?;
    with_program(path, &source, |program, source| {
        let bindings = shared::top_level_object_bindings(program);
        let scope = ast::Scope::new(program, path, ctx.resolver, &Default::default());
        let reexport = imports::sourced_reexport(program, export)
            .or_else(|| imports::imported_reexport(program, export, &scope.imports, true));
        let exported =
            ast::exported_expression(program).map(|expr| shared::expression_value(expr, &bindings));
        let external = reexport
            .as_ref()
            .is_some_and(|binding| other_package(&binding.source))
            || exported
                .and_then(|expr| require_source(expr, source))
                .is_some_and(|s| other_package(&s));
        let mut factory_call = None;
        let forwarded = exported
            .and_then(|expr| {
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
        // Determine the package before interpreting arguments. A forwarded
        // non-Babel factory can accept arbitrary runtime values without a gap.
        let (origin, options) = if let Some((module, name)) = forwarded {
            read(ctx, &module, &name, seen)
                .unwrap_or_else(|| (Source::Unreadable(module), Vec::new()))
        } else if external {
            (Source::OtherPackage, Vec::new())
        } else {
            (Source::Unknown(path.to_owned()), Vec::new())
        };
        if matches!(origin, Source::OtherPackage) {
            return (origin, options);
        }
        let mut reader = Wrapper {
            bindings,
            factory_call,
            imports: scope.imports,
            source,
            path,
            loads: reexport.is_some_and(|binding| {
                binding.source == "babel-jest"
                    && matches!(binding.imported.as_str(), "default" | "createTransformer")
            }),
            options,
        };
        reader.visit_program(program);
        let origin = if reader.loads { Source::Babel } else { origin };
        (origin, reader.options)
    })
    .ok()
}

struct Wrapper<'a> {
    bindings: std::collections::BTreeMap<String, &'a oxc_ast::ast::Expression<'a>>,
    source: &'a str,
    path: &'a Path,
    factory_call: Option<u32>,
    imports: std::collections::BTreeMap<String, imports::ImportBinding>,
    loads: bool,
    options: Vec<Value>,
}

fn require_source(expr: &Expression<'_>, source: &str) -> Option<String> {
    let Expression::CallExpression(call) = expr else {
        return None;
    };
    if !call.callee.is_specific_id("require") {
        return None;
    }
    shared::optional_string(call.arguments.first()?.as_expression()?, source)
}

fn other_package(source: &str) -> bool {
    source != "babel-jest" && !source.starts_with('.') && !Path::new(source).is_absolute()
}

impl<'a> Wrapper<'a> {
    // Resolve the receiver before reading options. Other packages also export
    // createTransformer, and their argument names have no Babel semantics.
    fn is_factory(&self, call: &'a CallExpression<'a>) -> bool {
        let callee = shared::expression_value(&call.callee, &self.bindings);
        if let Some(member) = callee.get_member_expr() {
            if member
                .static_property_name()
                .is_some_and(|name| name == "createTransformer")
            {
                let mut receiver = shared::expression_value(member.object(), &self.bindings);
                while let Some(parent) = receiver.get_member_expr() {
                    receiver = parent.object();
                }
                return match receiver {
                    Expression::Identifier(id) => self
                        .imports
                        .get(id.name.as_str())
                        .is_none_or(|binding| !other_package(&binding.source)),
                    _ => !require_source(receiver, self.source).is_some_and(|s| other_package(&s)),
                };
            }
        }
        if let Expression::Identifier(id) = callee {
            if let Some(binding) = self.imports.get(id.name.as_str()) {
                if binding.imported == "createTransformer" || id.name == "createTransformer" {
                    return !other_package(&binding.source);
                }
            } else if id.name == "createTransformer" {
                return true;
            }
        }
        self.factory_call == Some(call.span.start)
    }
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
        if self.is_factory(self.alloc(node)) {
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
