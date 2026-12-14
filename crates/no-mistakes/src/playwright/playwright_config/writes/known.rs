use super::super::ast_nav::{lookup, Property};
use super::Writes;
use oxc_ast::{
    ast::{BindingPattern, CallExpression, Expression},
    AstKind,
};

impl<'a> Writes<'_, 'a> {
    pub(super) fn config_wrapper(&self, callee: &Expression<'_>) -> bool {
        let (id, namespace) = match callee {
            Expression::Identifier(id) => (id, false),
            Expression::StaticMemberExpression(member)
                if member.property.name == "defineConfig" =>
            {
                let Expression::Identifier(id) = member.object.get_inner_expression() else {
                    return false;
                };
                (id, true)
            }
            _ => return false,
        };
        let Some(symbol) = self.symbol(id) else {
            return false;
        };
        let scope = self.semantic.scoping();
        if scope.symbol_is_mutated(symbol)
            || !scope.symbol_redeclarations(symbol).is_empty()
            || self.invalid.contains_key(&symbol)
        {
            return false;
        }
        let declaration = scope.symbol_declaration(symbol);
        let nodes = self.semantic.nodes();
        if let AstKind::VariableDeclarator(decl) = nodes.kind(declaration) {
            let Some(Expression::CallExpression(call)) = &decl.init else {
                return false;
            };
            let Some(source) = call.common_js_require() else {
                return false;
            };
            if !matches!(&call.callee, Expression::Identifier(require) if self.symbol(require).is_none())
                || !matches!(
                    crate::ast::js_literal(source).as_ref(),
                    "@playwright/test" | "playwright/test"
                )
            {
                return false;
            }
            return match &decl.id {
                BindingPattern::ObjectPattern(pattern) => {
                    !namespace
                        && pattern.properties.iter().any(|p| {
                            p.key.is_specific_static_name("defineConfig")
                                && p.value
                                    .get_binding_identifier()
                                    .is_some_and(|id| id.symbol_id.get() == Some(symbol))
                        })
                }
                _ => namespace,
            };
        }
        let AstKind::ImportDeclaration(import) = nodes.parent_kind(declaration) else {
            return false;
        };
        if !matches!(
            crate::ast::js_literal(&import.source).as_ref(),
            "@playwright/test" | "playwright/test"
        ) {
            return false;
        }
        match nodes.kind(declaration) {
            AstKind::ImportSpecifier(spec) => !namespace && spec.imported.name() == "defineConfig",
            AstKind::ImportNamespaceSpecifier(_) => namespace,
            _ => false,
        }
    }

    fn initializer(&self, value: &Expression<'_>) -> Option<&'a Expression<'a>> {
        let Expression::Identifier(id) = value.get_inner_expression() else {
            return None;
        };
        let AstKind::VariableDeclarator(decl) =
            self.semantic.symbol_declaration(self.symbol(id)?).kind()
        else {
            return None;
        };
        decl.init.as_ref().map(Expression::get_inner_expression)
    }

    // A fresh, empty metadata object cannot initially share a project. Keep
    // writes to its own fields separate from paths through a shared value.
    pub(super) fn fresh_metadata(&self, symbol: super::SymbolId, path: &[Option<String>]) -> bool {
        if !matches!(path, [Some(key), _] if key == "metadata") {
            return false;
        }
        let AstKind::VariableDeclarator(decl) = self.semantic.symbol_declaration(symbol).kind()
        else {
            return false;
        };
        let Some(Expression::ObjectExpression(object)) =
            decl.init.as_ref().map(Expression::get_inner_expression)
        else {
            return false;
        };
        matches!(lookup(object, &Default::default(), "metadata"), Property::Value(property, _)
            if matches!(property.value.get_inner_expression(), Expression::ObjectExpression(value) if value.properties.is_empty()))
    }

    pub(super) fn array_read(
        &self,
        receiver: &Expression<'_>,
        method: Option<&str>,
        call: &CallExpression<'_>,
    ) -> bool {
        match method {
            Some(
                "at" | "slice" | "includes" | "indexOf" | "concat" | "flat" | "entries" | "keys"
                | "values" | "toReversed" | "toSpliced" | "with",
            ) => {}
            Some("toSorted") if call.arguments.is_empty() => {}
            Some(
                "map" | "filter" | "find" | "some" | "every" | "flatMap" | "forEach" | "toSorted",
            ) if self.safe_callback(call) => {}
            _ => return false,
        }
        let value = self.initializer(receiver).unwrap_or(receiver);
        if let Some(member) = value.get_member_expr() {
            let Some(key) = member.static_property_name().and_then(|key| key.as_str()) else {
                return false;
            };
            let Some(Expression::ObjectExpression(object)) = self.initializer(member.object())
            else {
                return false;
            };
            return matches!(lookup(object, &Default::default(), key), Property::Value(property, _) if matches!(property.value.get_inner_expression(), Expression::ArrayExpression(_)));
        }
        matches!(value, Expression::ArrayExpression(_))
    }
}
