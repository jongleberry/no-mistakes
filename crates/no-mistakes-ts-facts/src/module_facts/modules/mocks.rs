use super::{
    loads, name, Argument, AstKind, CallExpression, Expression, FunctionBody, GetSpan,
    ImportExpression, NewExpression, ObjectExpression, ObjectPropertyKind, Semantic, Statement,
    TaggedTemplateExpression,
};

#[path = "mocks_hoisted.rs"]
pub(super) mod hoisted;

/// Vitest's module-promise overload erases its import expression. Require the
/// imported utility identity and default transform spellings; arbitrary aliases,
/// local objects and shadowed names remain ordinary runtime imports.
pub(super) fn typed_mock_import(
    import: &ImportExpression<'_>,
    node: oxc_semantic::NodeId,
    semantic: &Semantic<'_>,
) -> bool {
    if import.options.is_some() {
        return false;
    }
    let Some(AstKind::CallExpression(call)) = loads::unwrapped_parent(node, semantic) else {
        return false;
    };
    if call.arguments.len() != 2
        || call
            .arguments
            .first()
            .is_none_or(|arg| arg.span() != import.span)
    {
        return false;
    }
    vitest_mock_call(call, semantic)
        && call
            .arguments
            .get(1)
            .is_some_and(|arg| inert_factory(arg, semantic))
}

/// `vi.mock` or `vi.doMock` where `vi` is the non-type `vitest` import.
pub(super) fn vitest_mock_call(call: &CallExpression<'_>, semantic: &Semantic<'_>) -> bool {
    vitest_member_callee(call, semantic, &["mock", "doMock"])
}

pub(super) fn vitest_member_callee(
    call: &CallExpression<'_>,
    semantic: &Semantic<'_>,
    methods: &[&str],
) -> bool {
    if call.optional {
        return false;
    }
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return false;
    };
    if member.optional || !methods.contains(&member.property.name.as_str()) {
        return false;
    }
    let Expression::Identifier(object) = member.object.get_inner_expression() else {
        return false;
    };
    if !matches!(object.name.as_str(), "vi" | "vitest") {
        return false;
    }
    let Some(symbol) = object
        .reference_id
        .get()
        .and_then(|reference| semantic.scoping().get_reference(reference).symbol_id())
    else {
        return false;
    };
    vitest_binding(semantic.scoping().symbol_declaration(symbol), semantic)
}

pub(super) fn vitest_fn_call(
    call: &CallExpression<'_>,
    semantic: &Semantic<'_>,
    arg_ok: impl Fn(&Expression<'_>, &Semantic<'_>) -> bool,
) -> bool {
    vitest_member_callee(call, semantic, &["fn"])
        && call.arguments.iter().all(|arg| {
            arg.as_expression()
                .is_some_and(|expr| arg_ok(expr, semantic))
        })
}

pub(super) fn vitest_binding(declaration: oxc_semantic::NodeId, semantic: &Semantic<'_>) -> bool {
    let AstKind::ImportSpecifier(binding) = semantic.nodes().kind(declaration) else {
        return false;
    };
    if !matches!(name(&binding.imported).as_str(), "vi" | "vitest") || binding.import_kind.is_type()
    {
        return false;
    }
    matches!(semantic.nodes().parent_kind(declaration), AstKind::ImportDeclaration(import)
        if !import.import_kind.is_type() && crate::ast::js_literal(&import.source) == "vitest")
}

// A factory can implicitly load the original module through an argument or an
// opaque call. Retain uncertainty rather than assuming every mock is isolated.
fn inert_factory(argument: &Argument<'_>, semantic: &Semantic<'_>) -> bool {
    use oxc_ast_visit::Visit;
    let (params, replacement) = match argument {
        Argument::ArrowFunctionExpression(function) => (
            &function.params,
            function
                .body
                .as_expression()
                .or_else(|| function.body.as_function_body().and_then(sole_return)),
        ),
        Argument::FunctionExpression(function) if !function.generator => (
            &function.params,
            function.body.as_deref().and_then(sole_return),
        ),
        _ => return false,
    };
    if !params.items.is_empty() || params.rest.is_some() {
        return false;
    }
    let Some(expr) = replacement.map(Expression::get_inner_expression) else {
        return false;
    };
    let valid = match expr {
        Expression::ObjectExpression(object) => literal_object(object, semantic),
        other => hoisted::proven_value(other, semantic),
    };
    if !valid {
        return false;
    }
    let mut execution = FactoryExecution(false, semantic);
    execution.visit_argument(argument);
    !execution.0
}

struct FactoryExecution<'s, 'b>(bool, &'s Semantic<'b>);

impl<'a> oxc_ast_visit::Visit<'a> for FactoryExecution<'_, '_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if vitest_fn_call(call, self.1, literal_value) {
            oxc_ast_visit::walk::walk_call_expression(self, call);
        } else {
            self.0 = true;
        }
    }
    fn visit_new_expression(&mut self, _: &NewExpression<'a>) {
        self.0 = true;
    }
    fn visit_tagged_template_expression(&mut self, _: &TaggedTemplateExpression<'a>) {
        self.0 = true;
    }
    fn visit_import_expression(&mut self, _: &ImportExpression<'a>) {
        self.0 = true;
    }
}

pub(super) fn sole_return<'a>(body: &'a FunctionBody<'a>) -> Option<&'a Expression<'a>> {
    let [Statement::ReturnStatement(statement)] = body.statements.as_slice() else {
        return None;
    };
    statement.argument.as_ref()
}

fn literal_object(object: &ObjectExpression<'_>, semantic: &Semantic<'_>) -> bool {
    object.properties.iter().all(|property| {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return false;
        };
        !property.key.is_computed()
            && crate::ast::property_key_name(&property.key).is_some_and(|key| key != "__proto__")
            && literal_value(&property.value, semantic)
    })
}

fn literal_value(value: &Expression<'_>, semantic: &Semantic<'_>) -> bool {
    match value.get_inner_expression() {
        Expression::StringLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::BigIntLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_)
        | Expression::ArrowFunctionExpression(_)
        | Expression::FunctionExpression(_) => true,
        Expression::TemplateLiteral(template) => template.expressions.is_empty(),
        Expression::ObjectExpression(object) => literal_object(object, semantic),
        Expression::ArrayExpression(array) => array.elements.iter().all(|element| {
            element
                .as_expression()
                .is_some_and(|expr| literal_value(expr, semantic))
        }),
        Expression::CallExpression(call) => vitest_fn_call(call, semantic, literal_value),
        other => hoisted::proven_value(other, semantic),
    }
}
