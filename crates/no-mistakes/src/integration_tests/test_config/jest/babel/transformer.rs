//! A configured local transformer is itself a runner input. Only wrappers
//! loading babel-jest also inherit its Babel lookup.
use super::{
    files, lookup::Babel, read_request_source, with_program, MaterializeContext, Path, PathBuf,
    Value,
};
use oxc_ast::ast::{CallExpression, ImportDeclaration};
use oxc_ast_visit::{walk, Visit};

pub(super) struct Transformer {
    pub(super) babel: Option<Babel>,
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
                babel: Some(Babel::new(ctx, root, &value[1], configs)),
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
                        bindings:crate::integration_tests::test_config::shared::top_level_object_bindings(program),
                        source,
                        path: &module,
                        loads: false,
                        options: Value::Null,
                    };
                    reader.visit_program(program);
                    (reader.loads, reader.options)
                })
                .ok()
            })
            .unwrap_or_default();
        let babel = wrapper
            .0
            .then(|| Babel::new(ctx, root, &wrapper.1, configs));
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
    loads: bool,
    options: Value,
}

impl<'a> Visit<'a> for Wrapper<'a> {
    fn visit_import_declaration(&mut self, node: &ImportDeclaration<'a>) {
        self.loads |= node.source.value == "babel-jest";
    }

    fn visit_call_expression(&mut self, node: &CallExpression<'a>) {
        let first = node.arguments.first().and_then(|a| a.as_expression());
        if node.callee.is_specific_id("require") {
            self.loads |= first.is_some_and(|v| {
                crate::integration_tests::test_config::shared::optional_string(v, self.source)
                    .as_deref()
                    == Some("babel-jest")
            });
        }
        if let oxc_ast::ast::Expression::StaticMemberExpression(member) = &node.callee {
            if member.property.name == "createTransformer" {
                if let Some(value) = first {
                    self.options =
                        super::transforms::literal(value, &self.bindings, self.source, self.path);
                }
            }
        }
        walk::walk_call_expression(self, node);
    }
}
