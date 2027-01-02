use super::{sole_return, vitest_fn_call, vitest_member_callee, AstKind, Semantic};
use oxc_ast::ast::{
    Argument, BindingPattern, Expression, IdentifierReference, ObjectExpression,
    ObjectPropertyKind, PropertyKey,
};
use oxc_ast_visit::{walk, Visit};

pub(super) fn proven_value(expression: &Expression<'_>, semantic: &Semantic<'_>) -> bool {
    match expression.get_inner_expression() {
        Expression::Identifier(identifier) => proven_binding(identifier, None, semantic),
        Expression::StaticMemberExpression(member) if !member.optional => {
            let prop = member.property.name.as_str();
            if prop == "__proto__" {
                return false;
            }
            let Expression::Identifier(object) = member.object.get_inner_expression() else {
                return false;
            };
            proven_binding(object, Some(prop), semantic)
        }
        _ => false,
    }
}

fn proven_binding(
    identifier: &IdentifierReference<'_>,
    member: Option<&str>,
    semantic: &Semantic<'_>,
) -> bool {
    let Some(symbol) = identifier
        .reference_id
        .get()
        .and_then(|reference| semantic.scoping().get_reference(reference).symbol_id())
    else {
        return false;
    };
    if !semantic.scoping().symbol_flags(symbol).is_const_variable()
        || semantic
            .scoping()
            .get_resolved_references(symbol)
            .any(|reference| reference.is_write())
    {
        return false;
    }
    let declaration = semantic.scoping().symbol_declaration(symbol);
    let AstKind::VariableDeclarator(declarator) = semantic.nodes().kind(declaration) else {
        return false;
    };
    let top_level = matches!(
        semantic.nodes().parent_kind(declaration),
        AstKind::VariableDeclaration(_)
    ) && matches!(
        semantic
            .nodes()
            .parent_kind(semantic.nodes().parent_id(declaration)),
        AstKind::Program(_)
    );
    if !top_level {
        return false;
    }
    let picked_key = match &declarator.id {
        BindingPattern::BindingIdentifier(_) => member,
        BindingPattern::ObjectPattern(pattern) if member.is_none() && pattern.rest.is_none() => {
            let Some(key) = destructured_key(pattern.as_ref(), symbol) else {
                return false;
            };
            Some(key)
        }
        _ => return false,
    };
    let Some(object) = declarator
        .init
        .as_ref()
        .and_then(|init| hoisted_object(init, semantic))
    else {
        return false;
    };
    picked_key.is_none_or(|key| {
        object.properties.iter().any(|property| {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return false;
            };
            !property.key.is_computed()
                && crate::ast::property_key_name(&property.key).as_deref() == Some(key)
        })
    })
}

fn destructured_key<'a>(
    pattern: &'a oxc_ast::ast::ObjectPattern<'a>,
    symbol: oxc_semantic::SymbolId,
) -> Option<&'a str> {
    let prop = pattern.properties.iter().find(|prop| {
        matches!(
            &prop.value,
            BindingPattern::BindingIdentifier(binding) if binding.symbol_id() == symbol
        )
    })?;
    if prop.key.is_computed() {
        return None;
    }
    match &prop.key {
        PropertyKey::StaticIdentifier(id) if id.name != "__proto__" => Some(id.name.as_str()),
        PropertyKey::StringLiteral(lit) if lit.value != "__proto__" => lit.value.as_str(),
        _ => None,
    }
}

fn hoisted_object<'a>(
    init: &'a Expression<'a>,
    semantic: &Semantic<'a>,
) -> Option<&'a ObjectExpression<'a>> {
    let Expression::CallExpression(call) = init.get_inner_expression() else {
        return None;
    };
    if call.optional
        || call.arguments.len() != 1
        || !vitest_member_callee(call, semantic, &["hoisted"])
    {
        return None;
    }
    let argument = call.arguments.first()?;
    let (params, is_async, replacement) = match argument {
        Argument::ArrowFunctionExpression(function) => (
            &function.params,
            function.r#async,
            function
                .body
                .as_expression()
                .or_else(|| function.body.as_function_body().and_then(sole_return)),
        ),
        Argument::FunctionExpression(function) if !function.generator => (
            &function.params,
            function.r#async,
            function.body.as_deref().and_then(sole_return),
        ),
        _ => return None,
    };
    if is_async || !params.items.is_empty() || params.rest.is_some() {
        return None;
    }
    let Some(Expression::ObjectExpression(object)) =
        replacement.map(Expression::get_inner_expression)
    else {
        return None;
    };
    if !inert_object(object, semantic) {
        return None;
    }
    let mut execution = HoistedExecution(false, semantic);
    execution.visit_argument(argument);
    (!execution.0).then_some(object)
}

fn inert_object(object: &ObjectExpression<'_>, semantic: &Semantic<'_>) -> bool {
    object.properties.iter().all(|property| {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return false;
        };
        !property.key.is_computed()
            && crate::ast::property_key_name(&property.key).is_some_and(|key| key != "__proto__")
            && inert_value(&property.value, semantic)
    })
}

fn inert_value(value: &Expression<'_>, semantic: &Semantic<'_>) -> bool {
    match value.get_inner_expression() {
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => true,
        Expression::ObjectExpression(object) => inert_object(object, semantic),
        Expression::ArrayExpression(array) => array.elements.iter().all(|element| {
            element
                .as_expression()
                .is_some_and(|expr| inert_value(expr, semantic))
        }),
        Expression::TemplateLiteral(template) => template.expressions.is_empty(),
        Expression::CallExpression(call) => vitest_fn_call(call, semantic, inert_value),
        other => other.is_literal(),
    }
}

struct HoistedExecution<'s, 'b>(bool, &'s Semantic<'b>);

impl<'a> Visit<'a> for HoistedExecution<'_, '_> {
    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        if vitest_fn_call(call, self.1, inert_value) {
            walk::walk_call_expression(self, call);
        } else {
            self.0 = true;
        }
    }
    fn visit_new_expression(&mut self, _: &oxc_ast::ast::NewExpression<'a>) {
        self.0 = true;
    }
    fn visit_tagged_template_expression(&mut self, _: &oxc_ast::ast::TaggedTemplateExpression<'a>) {
        self.0 = true;
    }
    fn visit_import_expression(&mut self, _: &oxc_ast::ast::ImportExpression<'a>) {
        self.0 = true;
    }
}
