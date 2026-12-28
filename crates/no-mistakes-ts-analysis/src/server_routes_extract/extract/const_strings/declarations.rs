use super::super::helpers::const_string;
use super::{lookup, Callable, ConstStringScopes, HonoExport, LocalValue};
use oxc_ast::ast::{BindingPattern, Expression};

impl ConstStringScopes {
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
                    Some(LocalValue::Factory(key)) => LocalValue::SavedCall(key.clone()),
                    Some(LocalValue::Function(Callable::Factory(value), _)) => {
                        LocalValue::Function(Callable::Direct(value.clone()), None)
                    }
                    Some(LocalValue::Function(Callable::Direct(HonoExport::PathBuilder(_)), _)) => {
                        LocalValue::DynamicPath
                    }
                    _ => LocalValue::SavedCall(id.name.to_string()),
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
                Some(LocalValue::Receiver(name)) => LocalValue::Receiver(name.clone()),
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
