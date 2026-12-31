use super::super::helpers::const_string;
use super::{lookup, Callable, ConstStringScopes, HonoExport, LocalValue};
use oxc_ast::ast::{BindingPattern, Expression};

impl ConstStringScopes {
    // The visitor pushes block and function scopes in lockstep with Bun's
    // shadow stack. A var survives its block, including when it masks MSW.
    pub(in crate::server_routes_extract::extract) fn finish_var(
        &mut self,
        decl: &oxc_ast::ast::VariableDeclaration<'_>,
        owner: Option<usize>,
    ) {
        let target = self
            .scopes
            .split_last_mut()
            .and_then(|(block, parents)| Some((block, parents.get_mut(owner?)?)));
        let Some((block, function)) = target else {
            return;
        };
        for binding in &decl.declarations {
            for id in binding.id.get_binding_identifiers() {
                let name = id.name.as_str();
                if let Some(value) = block.remove(name) {
                    if binding.init.is_some() || !function.contains_key(name) {
                        function.insert(name.to_owned(), value);
                    }
                }
            }
        }
    }

    pub(in crate::server_routes_extract::extract) fn record_declarator(
        &mut self,
        pattern: &BindingPattern<'_>,
        init: Option<&Expression<'_>>,
    ) {
        let BindingPattern::BindingIdentifier(id) = pattern else {
            return self.clear_pattern(pattern);
        };
        let constants = lookup(self.module_scope().then_some(&self.constants));
        let value = match init.map(Expression::get_inner_expression) {
            Some(Expression::FunctionExpression(function)) => LocalValue::Function(
                Callable::function(function, &constants),
                Some(function.params.span.start),
            ),
            Some(Expression::ArrowFunctionExpression(arrow)) => LocalValue::Function(
                Callable::arrow(arrow, &constants),
                Some(arrow.params.span.start),
            ),
            Some(Expression::CallExpression(call)) if self.env_string(call) => {
                LocalValue::DynamicPath
            }
            Some(Expression::CallExpression(call)) => match call.callee.get_inner_expression() {
                Expression::StaticMemberExpression(m) if m.property.name == "withTypeProvider" => {
                    super::super::helpers::object_identifier(&m.object)
                        .map(|parent| LocalValue::Receiver(self.receiver(&parent).to_owned()))
                        .unwrap_or(LocalValue::Unknown)
                }
                Expression::Identifier(id) => match self.lookup(id.name.as_str()) {
                    Some(LocalValue::Function(Callable::Factory(value), _)) => {
                        LocalValue::Function(Callable::Direct(value.clone()), None)
                    }
                    Some(LocalValue::Function(Callable::Direct(HonoExport::PathBuilder(_)), _)) => {
                        LocalValue::DynamicPath
                    }
                    _ => LocalValue::SavedCall(self.factory_key(id.name.as_str())),
                },
                _ => LocalValue::Unknown,
            },
            Some(Expression::TemplateLiteral(t)) if !t.expressions.is_empty() => {
                LocalValue::DynamicPath
            }
            Some(Expression::NewExpression(new)) if matches!(&new.callee, Expression::Identifier(ctor) if ctor.name == "URLSearchParams") => {
                LocalValue::SearchParams
            }
            Some(Expression::Identifier(parent)) => match self.lookup(parent.name.as_str()) {
                Some(LocalValue::MockHttp) => LocalValue::MockHttp,
                Some(LocalValue::Receiver(name)) => LocalValue::Receiver(name.clone()),
                Some(LocalValue::Hono(index)) => LocalValue::Hono(*index),
                _ => LocalValue::Unknown,
            },
            _ => init
                .and_then(const_string)
                .map_or(LocalValue::Unknown, LocalValue::Text),
        };
        if let Some(scope) = self.scopes.last_mut() {
            // A bare var redeclaration does not assign over a hoisted function.
            if init.is_some() || !scope.contains_key(id.name.as_str()) {
                scope.insert(id.name.to_string(), value);
            }
        }
    }
}
