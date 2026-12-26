use super::{static_key, Expression, ImportRef, Syntax};
use oxc_ast::ast::{BindingPattern, FormalParameters, IdentifierReference};
use oxc_semantic::SymbolId;

impl<'ast> Syntax<'_, 'ast> {
    pub fn browser_params<'a>(
        &self,
        callback: &'a Expression<'ast>,
    ) -> Option<&'a FormalParameters<'ast>> {
        let params: &FormalParameters<'ast> = match callback.get_inner_expression() {
            Expression::ConditionalExpression(choice) => {
                return self
                    .browser_params(&choice.consequent)
                    .or_else(|| self.browser_params(&choice.alternate))
            }
            Expression::ArrowFunctionExpression(function) => &function.params,
            Expression::FunctionExpression(function) => &function.params,
            Expression::Identifier(id) => self.named_callback_params(id)?,
            _ => return None,
        };
        let pattern = &params.items.first()?.pattern;
        fixture(Some(pattern), "page").or_else(|| fixture(Some(pattern), "context"))?;
        Some(params)
    }

    fn named_callback_params(
        &self,
        id: &IdentifierReference<'_>,
    ) -> Option<&'ast FormalParameters<'ast>> {
        let symbol = self.symbol(id)?;
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        let kind = self.semantic.nodes().kind(declaration);
        if let Some(function) = kind.as_function() {
            return Some(&function.params);
        }
        match kind
            .as_variable_declarator()?
            .init
            .as_ref()?
            .get_inner_expression()
        {
            Expression::ArrowFunctionExpression(function) => Some(&function.params),
            Expression::FunctionExpression(function) => Some(&function.params),
            _ => None,
        }
    }

    pub fn registrar_import(&self, value: super::Value) -> Option<ImportRef> {
        let symbol = match value {
            super::Value::Import(import) => return Some(import),
            super::Value::Binding(symbol) => symbol,
            _ => return None,
        };
        let packages = self.packages?;
        let declaration = self
            .semantic
            .nodes()
            .kind(self.semantic.scoping().symbol_declaration(symbol))
            .as_variable_declarator()?;
        if !declaration.id.is_binding_identifier() {
            return None;
        }
        let Expression::CallExpression(call) = declaration.init.as_ref()?.get_inner_expression()
        else {
            return None;
        };
        let super::Value::Member(owner, method) = self.value(&call.callee).ok()? else {
            return None;
        };
        let super::Value::Import(import) = *owner else {
            return None;
        };
        (!call.optional
            && method == "extend"
            && import.name.as_ref() == "test"
            && packages.contains(import.specifier.as_ref()))
        .then_some(import)
    }

    pub fn bound_registrar_factory(&self, callee: &Expression<'_>) -> Option<ImportRef> {
        let Expression::Identifier(binding) = callee.get_inner_expression() else {
            return None;
        };
        let symbol = self.symbol(binding)?;
        let scope = self.semantic.scoping();
        let declaration = self
            .semantic
            .nodes()
            .kind(scope.symbol_declaration(symbol))
            .as_variable_declarator()?;
        let initializer = declaration.init.as_ref()?.get_inner_expression();
        let initializer = match initializer {
            Expression::AwaitExpression(awaited) => awaited.argument.get_inner_expression(),
            expression => expression,
        };
        let Expression::CallExpression(factory) = initializer else {
            return None;
        };
        if factory.optional || !declaration.id.is_binding_identifier() {
            return None;
        }
        let Expression::Identifier(import) = factory.callee.get_inner_expression() else {
            return None;
        };
        self.imports.get(&self.symbol(import)?).cloned()
    }
}

pub(in crate::test_flow) fn fixture(
    pattern: Option<&BindingPattern<'_>>,
    name: &str,
) -> Option<SymbolId> {
    let BindingPattern::ObjectPattern(pattern) = pattern? else {
        return None;
    };
    pattern.properties.iter().find_map(|field| {
        if !static_key(&field.key, name) {
            return None;
        }
        let BindingPattern::BindingIdentifier(id) = &field.value else {
            return None;
        };
        id.symbol_id.get()
    })
}

const BUILTIN_FIXTURES: &[&str] = &[
    "acceptDownloads",
    "actionTimeout",
    "baseURL",
    "browser",
    "browserName",
    "bypassCSP",
    "channel",
    "clientCertificates",
    "colorScheme",
    "connectOptions",
    "contextOptions",
    "contrast",
    "defaultBrowserType",
    "deviceScaleFactor",
    "extraHTTPHeaders",
    "forcedColors",
    "geolocation",
    "hasTouch",
    "headless",
    "httpCredentials",
    "ignoreHTTPSErrors",
    "isMobile",
    "javaScriptEnabled",
    "launchOptions",
    "locale",
    "navigationTimeout",
    "offline",
    "permissions",
    "playwright",
    "proxy",
    "reducedMotion",
    "request",
    "screenshot",
    "serviceWorkers",
    "storageState",
    "testIdAttribute",
    "timezoneId",
    "trace",
    "userAgent",
    "video",
    "viewport",
];

pub(in crate::test_flow) fn custom_fixtures(pattern: Option<&BindingPattern<'_>>) -> Vec<SymbolId> {
    let Some(BindingPattern::ObjectPattern(pattern)) = pattern else {
        return Vec::new();
    };
    pattern
        .properties
        .iter()
        .filter_map(|field| {
            let key = field.key.static_name()?;
            let name = key.as_str()?;
            if matches!(name, "page" | "context") || BUILTIN_FIXTURES.contains(&name) {
                return None;
            }
            let BindingPattern::BindingIdentifier(id) = &field.value else {
                return None;
            };
            id.symbol_id.get()
        })
        .collect()
}
