use super::super::{bindings::Runner, Collector};
use no_mistakes_ts_facts::ast::{js_literal, module_export_name, property_key_name};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, BindingPattern, CallExpression, Expression, IdentifierReference};
use oxc_ast::AstKind;
use oxc_semantic::SymbolId;

/// The module that a value comes from.
pub(super) struct Origin {
    pub(super) module: String,
    /// The export, then the members read from it. A `require` that is used as
    /// a whole has none.
    pub(super) names: Vec<String>,
    /// The module object of an ES import, which is no value of a config.
    pub(super) namespace: bool,
}

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn origin(&self, value: &Expression<'ast>) -> Option<Origin> {
        self.trace(value, Vec::new())
    }

    /// `names` holds the members that were read, from the last to the first.
    fn trace(&self, value: &Expression<'ast>, mut names: Vec<String>) -> Option<Origin> {
        let mut value = unwrap_ts_wrappers(value);
        while let Some(member) = value.as_member_expression() {
            names.push(member.static_property_name()?.as_str()?.to_owned());
            value = unwrap_ts_wrappers(member.object());
        }
        match value {
            Expression::Identifier(identifier) => self.trace_name(identifier, names),
            Expression::CallExpression(call) => {
                let module = self.required(call)?;
                names.reverse();
                Some(Origin {
                    module,
                    names,
                    namespace: false,
                })
            }
            _ => None,
        }
    }

    pub(super) fn trace_name(
        &self,
        identifier: &IdentifierReference<'ast>,
        mut names: Vec<String>,
    ) -> Option<Origin> {
        let symbol = self.bindings.symbol(identifier)?;
        let nodes = self.bindings.semantic.nodes();
        let scope = self.bindings.semantic.scoping();
        let declaration = scope.symbol_declaration(symbol);
        let mut namespace = false;
        match nodes.kind(declaration) {
            AstKind::ImportSpecifier(import) => {
                names.push(module_export_name(&import.imported).into_owned());
            }
            AstKind::ImportDefaultSpecifier(_) => names.push("default".into()),
            AstKind::ImportNamespaceSpecifier(_) => namespace = names.is_empty(),
            AstKind::VariableDeclarator(declarator)
                // A constant that is read before it is set could name itself.
                if !scope.symbol_is_mutated(symbol)
                    && declarator.span.end <= identifier.span.start =>
            {
                names.extend(bound_name(&declarator.id, symbol)?);
                return self.trace(declarator.init.as_ref()?, names);
            }
            _ => return None,
        }
        let AstKind::ImportDeclaration(import) = nodes.parent_kind(declaration) else {
            return None;
        };
        names.reverse();
        Some(Origin {
            module: js_literal(&import.source).into_owned(),
            names,
            namespace,
        })
    }

    /// The module that `require("...")` loads.
    fn required(&self, call: &CallExpression<'ast>) -> Option<String> {
        let Expression::Identifier(require) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        let [argument] = call.arguments.as_slice() else {
            return None;
        };
        let Some(Expression::StringLiteral(module)) = argument.as_expression() else {
            return None;
        };
        (require.name == "require" && self.bindings.symbol(require).is_none())
            .then(|| js_literal(module).into_owned())
    }

    /// The arguments that `call` returns as the config of `runner`.
    pub(super) fn merged_arguments(
        &self,
        call: &'ast CallExpression<'ast>,
        runner: Runner,
    ) -> Option<&'ast [Argument<'ast>]> {
        let origin = self.origin(&call.callee)?;
        let [name] = origin.exported() else {
            return None;
        };
        let mut arguments = call.arguments.as_slice();
        if name == "getViteConfig" {
            // The second argument holds Astro's own options.
            arguments = &arguments[..arguments.len().min(1)];
        }
        config_function(&origin.module, name, runner).then_some(arguments)
    }

    /// The settings that a runner exports, none of which is a retry count.
    pub(super) fn is_runner_default(&self, value: &Expression<'ast>) -> bool {
        self.origin(value)
            .is_some_and(|origin| match origin.exported() {
                [name] => name == "configDefaults" && origin.module == "vitest/config",
                [name, _] => name == "devices" && playwright(&origin.module),
                _ => false,
            })
    }
}

impl Origin {
    /// The names without the `default` that a CommonJS module is imported by.
    fn exported(&self) -> &[String] {
        match self.names.as_slice() {
            [default, names @ ..] if default == "default" => names,
            names => names,
        }
    }
}

/// The key that a binding reads: none for `const name = ...`.
pub(in super::super) fn bound_name(
    pattern: &BindingPattern<'_>,
    symbol: SymbolId,
) -> Option<Option<String>> {
    match pattern {
        BindingPattern::BindingIdentifier(_) => Some(None),
        BindingPattern::ObjectPattern(object) => {
            let property = object.properties.iter().find(|property| {
                let bound = property.value.get_binding_identifier();
                bound.is_some_and(|bound| bound.symbol_id.get() == Some(symbol))
            })?;
            Some(Some(property_key_name(&property.key)?.into_owned()))
        }
        _ => None,
    }
}

fn playwright(module: &str) -> bool {
    matches!(module, "@playwright/test" | "playwright/test")
        || module.starts_with("@playwright/experimental-ct-")
        || module.starts_with("next/experimental/testmode/playwright")
}

fn config_function(module: &str, name: &str, runner: Runner) -> bool {
    if runner == Runner::Playwright {
        return name == "defineConfig" && playwright(module);
    }
    match module {
        "vitest/config" | "vitest" | "vite" | "vite-plus" => {
            matches!(name, "defineConfig" | "defineProject" | "mergeConfig")
        }
        "@nuxt/test-utils/config" => {
            matches!(name, "defineVitestConfig" | "defineVitestProject")
        }
        "@cloudflare/vitest-pool-workers/config" => {
            matches!(name, "defineWorkersConfig" | "defineWorkersProject")
        }
        "astro/config" => name == "getViteConfig",
        _ => false,
    }
}
