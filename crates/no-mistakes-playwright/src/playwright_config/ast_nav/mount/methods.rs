use super::{arguments, calls, patterns, BTreeMap, Expression, MountWrites, Program};
use oxc_ast::ast::{CallExpression, Function, ObjectMethodKind, ObjectPropertyKind};

pub(super) fn result<'a>(
    program: &'a Program<'a>,
    call: &'a CallExpression<'a>,
    scope: &mut BTreeMap<String, &'a Expression<'a>>,
    written: &MountWrites,
    evidence: &mut Option<u32>,
) -> Option<&'a Expression<'a>> {
    let args = arguments::values(call, scope, written);
    let method = local_method(call, scope, written);
    let factory = method
        .map(|function| function.params.as_ref())
        .or_else(|| calls::parameters(program, scope, call, &args.values, written, None));
    if args.uncertain(factory) {
        *evidence = Some(call.span.start);
        return None;
    }
    if let Some(params) = factory {
        calls::bind_arguments(scope, params, &args.values, written);
        if let Some(function) = method {
            return super::returned(program, function.body.as_deref()?, scope, written, evidence);
        }
        Some(&call.callee)
    } else if !call.arguments.is_empty() {
        args.values.first().copied().flatten()
    } else {
        Some(&call.callee)
    }
}

// Property lookup treats methods and accessors alike for ordinary reads.
// Only a method can supply a callable body here. Honor last-write precedence.
fn local_method<'a>(
    call: &'a CallExpression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: &MountWrites,
) -> Option<&'a Function<'a>> {
    let member = call.callee.get_inner_expression().as_member_expression()?;
    let key = member.static_property_name()?.as_str()?;
    let Expression::ObjectExpression(object) =
        patterns::supplied(member.object(), bindings, Some(written))?
    else {
        return None;
    };
    let super::super::Property::Accessor(span) = super::super::lookup(object, bindings, key) else {
        return None;
    };
    object.properties.iter().find_map(|property| {
        let ObjectPropertyKind::MethodProperty(method) = property else {
            return None;
        };
        (method.span == span
            && !matches!(method.kind, ObjectMethodKind::Get | ObjectMethodKind::Set))
        .then_some(method.value.as_ref())
    })
}
