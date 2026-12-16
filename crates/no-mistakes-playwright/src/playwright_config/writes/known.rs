use super::super::ast_nav::{lookup, Property};
use super::Writes;
use oxc_ast::{
    ast::{BindingPattern, CallExpression, Expression},
    AstKind,
};

impl<'a> Writes<'_, 'a> {
    // Treat only an unshadowed console.log of a single literal array as
    // observation. Format strings and additional arguments can invoke coercion.
    pub(super) fn logs_literal_array(&self, call: &CallExpression<'_>) -> bool {
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return false;
        };
        let Expression::Identifier(id) = member.object.get_inner_expression() else {
            return false;
        };
        if id.name != "console"
            || member.property.name != "log"
            || self.symbol(id).is_some()
            || self
                .semantic
                .scoping()
                .root_unresolved_references()
                .get("console")
                .is_none_or(|refs| refs.len() != 1)
        {
            return false;
        }
        let [arg] = call.arguments.as_slice() else {
            return false;
        };
        let Some(Expression::Identifier(array)) = arg.as_expression() else {
            return false;
        };
        let Some(symbol) = self.symbol(array) else {
            return false;
        };
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        matches!(self.semantic.nodes().kind(declaration), AstKind::VariableDeclarator(var)
            if matches!(var.init.as_ref(), Some(Expression::ArrayExpression(_))))
    }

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

    // Replacing a field on an inline metadata object cannot mutate a project
    // stored in that field. Stop at aliases, accessors and dynamic receivers.
    pub(super) fn metadata_write(
        &self,
        symbol: super::SymbolId,
        path: &[Option<String>],
        selected: bool,
    ) -> bool {
        let start = usize::from(selected);
        if path.len() < start + 2 || path[start].as_deref() != Some("metadata") {
            return false;
        }
        let AstKind::VariableDeclarator(decl) = self.semantic.symbol_declaration(symbol).kind()
        else {
            return false;
        };
        let Some(Expression::ObjectExpression(mut_receiver)) =
            decl.init.as_ref().map(Expression::get_inner_expression)
        else {
            return false;
        };
        let mut receiver = mut_receiver.as_ref();
        for key in &path[..path.len() - 1] {
            let Some(key) = key else { return false };
            let Property::Value(property, _) = lookup(receiver, &Default::default(), key) else {
                return false;
            };
            let Expression::ObjectExpression(object) = property.value.get_inner_expression() else {
                return false;
            };
            receiver = object.as_ref();
        }
        // An assignment may invoke a setter on the destination itself.
        path.last().and_then(Option::as_deref).is_some_and(|key| {
            matches!(
                lookup(receiver, &Default::default(), key),
                Property::Absent | Property::Value(..)
            )
        })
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
