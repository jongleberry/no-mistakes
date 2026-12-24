//! Spreads of Playwright's own device descriptors, such as `devices["Desktop Chrome"]`.
use crate::ast::js_literal;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingPattern, Expression, ImportDeclarationSpecifier, Program, Statement, VariableDeclarator,
};
use std::collections::{BTreeMap, BTreeSet};

/// Every key a descriptor in playwright-core's device registry can hold.
const DESCRIPTOR_KEYS: [&str; 7] = [
    "userAgent",
    "viewport",
    "screen",
    "deviceScaleFactor",
    "isMobile",
    "hasTouch",
    "defaultBrowserType",
];

/// Local names bound to the `devices` export of a Playwright package.
#[derive(Default)]
pub struct DeviceNames {
    registries: BTreeSet<String>,
    namespaces: BTreeSet<String>,
}

impl DeviceNames {
    pub fn from_program(program: &Program<'_>) -> Self {
        let mut names = Self::default();
        for statement in &program.body {
            match statement {
                Statement::ImportDeclaration(import) => {
                    let source = js_literal(&import.source);
                    for specifier in import.specifiers.iter().flatten() {
                        let imported = match specifier {
                            ImportDeclarationSpecifier::ImportSpecifier(spec) => {
                                crate::ast::module_export_name(&spec.imported)
                            }
                            ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => "*".into(),
                            ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => continue,
                        };
                        names.bind(&specifier.local().name, &source, &imported);
                    }
                }
                Statement::VariableDeclaration(declaration) => {
                    for declarator in &declaration.declarations {
                        names.bind_require(declarator);
                    }
                }
                _ => {}
            }
        }
        names
    }

    /// Record one imported binding. `*` is the module namespace.
    pub fn bind(&mut self, local: &str, source: &str, imported: &str) {
        let names = match imported {
            "devices" => &mut self.registries,
            "*" => &mut self.namespaces,
            _ => return,
        };
        if is_playwright_package(source) {
            names.insert(local.to_string());
        }
    }

    fn bind_require(&mut self, declarator: &VariableDeclarator<'_>) {
        let Some(source) = declarator.init.as_ref().and_then(required_package) else {
            return;
        };
        match &declarator.id {
            BindingPattern::BindingIdentifier(id) => self.bind(&id.name, &source, "*"),
            BindingPattern::ObjectPattern(pattern) => {
                for property in &pattern.properties {
                    if let Some(local) = property.value.get_binding_identifier() {
                        if property.key.is_specific_static_name("devices") {
                            self.bind(&local.name, &source, "devices");
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// Whether `expression` reads one descriptor, which never holds `key`.
    pub(super) fn descriptor_omits(
        &self,
        expression: &Expression<'_>,
        key: &str,
        bindings: &BTreeMap<String, &Expression<'_>>,
    ) -> bool {
        let Some(member) = expression.as_member_expression() else {
            return false;
        };
        !DESCRIPTOR_KEYS.contains(&key)
            && match unwrap_ts_wrappers(member.object()) {
                Expression::Identifier(id) => {
                    // A binding in scope, such as a local `devices` map, shadows the import.
                    !bindings.contains_key(id.name.as_str())
                        && self.registries.contains(id.name.as_str())
                }
                Expression::StaticMemberExpression(registry)
                    if registry.property.name == "devices" =>
                {
                    matches!(unwrap_ts_wrappers(&registry.object), Expression::Identifier(id)
                        if self.namespaces.contains(id.name.as_str())
                            && bindings
                                .get(id.name.as_str())
                                .is_none_or(|bound| required_package(bound).is_some()))
                }
                _ => false,
            }
    }
}

fn is_playwright_package(source: &str) -> bool {
    matches!(
        source,
        "@playwright/test" | "playwright/test" | "playwright" | "playwright-core"
    ) || source.starts_with("@playwright/experimental-ct-")
}

fn required_package(expression: &Expression<'_>) -> Option<String> {
    let Expression::CallExpression(call) = unwrap_ts_wrappers(expression) else {
        return None;
    };
    Some(js_literal(call.common_js_require()?).into_owned())
}
