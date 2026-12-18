//! Binding a callback's parameter pattern to one element of a closed set.
use super::Val;
use crate::syntax_helpers::static_property_key_name;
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
                let key = static_property_key_name(&property.key)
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
