//! A configured local transformer is itself a runner input. Only wrappers
//! loading babel-jest also inherit its Babel lookup.
use super::{
    files, lookup::Babel, read_request_source, with_program, MaterializeContext, Path, PathBuf,
    Value,
};
use crate::integration_tests::test_config::shared;
use oxc_ast::ast::{CallExpression, ExportFromDeclaration, Expression, ImportDeclaration};
use oxc_ast_visit::{walk, Visit};

#[derive(Default)]
pub(super) struct Transformer {
    pub(super) babel: Vec<Babel>,
    pub(super) module: Option<PathBuf>,
}

impl Transformer {
    pub(super) fn new(
        ctx: &MaterializeContext<'_>,
        root: &Path,
        value: &Value,
        configs: &mut files::Configs,
    ) -> Option<Self> {
        let name = value.as_str().or_else(|| value[0].as_str());
        if name.is_none_or(|s| s == "babel-jest" || s.contains("/babel-jest/")) {
            return Some(Self {
                babel: lookups(ctx, root, &value[1], configs),
                module: None,
            });
        }
        let name = super::super::mapper::expand_root_dir_in_value(name?, root);
        let from = no_mistakes_invocation::RepoPath::resolve_os_path(root, "jest.config.js");
        let module = files::local(ctx, &from, &name)?;
        let wrapper = read_request_source(&module)
            .ok()
            .and_then(|source| {
                with_program(&module, &source, |program, source| {
                    let mut reader = Wrapper {
                        bindings: shared::top_level_object_bindings(program),
                        factories: super::super::ast::collect_imports(program)
                            .into_iter()
                            .filter(|(_, binding)| {
                                binding.source == "babel-jest"
                                    && binding.imported == "createTransformer"
                            })
                            .map(|(name, _)| name)
                            .collect(),
                        source,
                        path: &module,
                        loads: false,
                        options: None,
                    };
                    reader.visit_program(program);
                    (reader.loads, reader.options)
                })
                .ok()
            })
            .unwrap_or_default();
        let babel = if wrapper.0 {
            lookups(ctx, root, wrapper.1.as_ref().unwrap_or(&value[1]), configs)
        } else {
            Vec::new()
        };
        Some(Self {
            babel,
            module: Some(module),
        })
    }
}

struct Wrapper<'a> {
    bindings: std::collections::BTreeMap<String, &'a oxc_ast::ast::Expression<'a>>,
    source: &'a str,
    path: &'a Path,
    factories: std::collections::BTreeSet<String>,
    loads: bool,
    options: Option<Value>,
}

impl<'a> Visit<'a> for Wrapper<'a> {
    fn visit_export_from_declaration(&mut self, node: &ExportFromDeclaration<'a>) {
        self.loads |= node.source.value == "babel-jest"
            && node
                .specifiers
                .iter()
                .any(|s| s.local.name() == "default" && s.exported.name() == "default");
        walk::walk_export_from_declaration(self, node);
    }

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
        if factory {
            self.options = Some(first.map_or(Value::Null, |value| {
                super::transforms::literal(value, &self.bindings, self.source, self.path)
            }));
        }
        walk::walk_call_expression(self, node);
    }
}

// A spread may replace any subset of these three paths independently.
// Expand at most eight combinations once per transform, never per file.
fn lookups(
    ctx: &MaterializeContext<'_>,
    root: &Path,
    options: &Value,
    configs: &mut files::Configs,
) -> Vec<Babel> {
    let mut candidates = vec![options.clone()];
    for key in ["cwd", "root", "configFile"] {
        if let Some(previous) = options[key].as_array().and_then(|a| a.first()) {
            for index in 0..candidates.len() {
                let mut earlier = candidates[index].clone();
                earlier[key] = previous.clone();
                candidates[index][key] = Value::Null;
                candidates.push(earlier);
            }
        }
    }
    candidates
        .iter()
        .map(|options| Babel::new(ctx, root, options, configs))
        .collect()
}
