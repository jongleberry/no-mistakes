//! Binding a callback's parameter pattern to one element of a closed set.
use super::Val;
use crate::syntax_helpers::cooked_property_key_name;
use oxc_ast::ast::BindingPattern;

/// Bind a parameter pattern to an element: a plain name, or an object or array
/// pattern of plain names (no defaults, rests or computed keys).
pub(super) fn bind(
    pattern: &BindingPattern<'_>,
    value: &Val,
    out: &mut Vec<(String, Val)>,
) -> Result<(), String> {
    match pattern {
        BindingPattern::BindingIdentifier(id) => out.push((id.name.to_string(), value.clone())),
        BindingPattern::ObjectPattern(object) => {
            let Val::Obj(fields) = value else {
                return Err("it destructures a non-object".into());
            };
            if object.rest.is_some() {
                return Err("its parameter has a rest pattern".into());
            }
            for property in &object.properties {
                let key = cooked_property_key_name(&property.key)
                    .filter(|_| !property.key.is_computed())
                    .ok_or("its parameter has a computed key")?;
                let (_, field) = fields
                    .iter()
                    .find(|(name, _)| name == key.as_ref())
                    .ok_or_else(|| format!("it destructures missing field {key}"))?;
                bind(&property.value, field, out)?;
            }
        }
        BindingPattern::ArrayPattern(array) => {
            let Val::Arr(items) = value else {
                return Err("it destructures a non-array".into());
            };
            if array.rest.is_some() {
                return Err("its parameter has a rest pattern".into());
            }
            for (index, element) in array.elements.iter().enumerate() {
                if let Some(pattern) = element.as_binding_pattern() {
                    let item = items
                        .get(index)
                        .ok_or_else(|| format!("it destructures missing item {index}"))?;
                    bind(pattern, item, out)?;
                }
            }
        }
        _ => return Err("its parameter is not a plain name or a destructuring".into()),
    }
    Ok(())
}

/// A single local projection followed by a return. Reject shadowing, including
/// A single local projection followed by a return. The local may shadow an
/// outer binding, but its initializer cannot read the local before it is defined.
    callback: &oxc_ast::ast::ArrowFunctionExpression<'_>,
    mut env: super::Env<'_, '_>,
) -> Result<Val, String> {
    use oxc_ast::ast::Statement;
    let err = "it has a block body";
    let [Statement::VariableDeclaration(decl), Statement::ReturnStatement(ret)] = callback
        .body
        .as_function_body()
        .ok_or(err)?
        .statements
        .as_slice()
    else {
        return Err(err.into());
    };
    let [item] = decl.declarations.as_slice() else {
        return Err(err.into());
    };
    let BindingPattern::BindingIdentifier(id) = &item.id else {
        return Err(err.into());
    };
    if !decl.kind.is_const() {
        return Err(err.into());
    }
    std::rc::Rc::make_mut(&mut env.elems).push((id.name.to_string(), Val::Opaque(err.into())));
    let value = super::eval(item.init.as_ref().ok_or(err)?, &env)?;
    std::rc::Rc::make_mut(&mut env.elems).push((id.name.to_string(), value));
    super::eval(ret.argument.as_ref().ok_or(err)?, &env)
}
