use super::syntax::unquote_csharp_string;
use super::{clean_ident, PathPart, PathTemplate};
use std::collections::BTreeMap;
use tree_sitter::Node;

#[derive(Debug, Clone)]
pub(super) struct Parameter {
    name: String,
    default: Option<PathTemplate>,
    variadic: bool,
}

pub(super) fn parameters(method: Node<'_>, source: &str) -> Vec<Parameter> {
    let Some(list) = method.child_by_field_name("parameters") else {
        return Vec::new();
    };
    let mut cursor = list.walk();
    list.named_children(&mut cursor)
        .filter_map(|node| {
            // The grammar inlines the final `params` declaration into parameter_list.
            let (name, variadic) = match node.kind() {
                "parameter" => (node.child_by_field_name("name")?, false),
                "identifier" if Some(node) == list.child_by_field_name("name") => (node, true),
                _ => return None,
            };
            let default = name
                .next_named_sibling()
                .and_then(|value| unquote_csharp_string(value, source))
                .map(|s| PathTemplate::from_literals(vec![s]));
            Some(Parameter {
                name: clean_ident(name, source),
                default,
                variadic,
            })
        })
        .collect()
}

pub(super) fn bindings(
    params: &[Parameter],
    row: Option<Vec<Option<PathTemplate>>>,
) -> BTreeMap<String, PathTemplate> {
    let values = row.and_then(|args| bind(params, args.into_iter().map(|arg| (None, arg))));
    params
        .iter()
        .enumerate()
        .map(|(idx, param)| {
            let value = values
                .as_ref()
                .and_then(|v| v[idx].clone())
                .unwrap_or_else(|| PathTemplate {
                    parts: vec![PathPart::Param(idx)],
                });
            (param.name.clone(), value)
        })
        .collect()
}

// Defaults apply only to omitted arguments. An explicit unknown value occupies
// its slot and must never fall back to a different path.
pub(super) fn bind<'a>(
    params: &[Parameter],
    args: impl Iterator<Item = (Option<&'a str>, Option<PathTemplate>)>,
) -> Option<Vec<Option<PathTemplate>>> {
    let mut slots: Vec<_> = params.iter().map(|param| param.default.clone()).collect();
    let variadic = params.last().is_some_and(|p| p.variadic);
    let mut rest = Some(Vec::new());
    for (position, (label, value)) in args.enumerate() {
        let idx = match label {
            Some(name) => params.iter().position(|p| p.name == name)?,
            None if variadic => position.min(params.len() - 1),
            None => position,
        };
        if params.get(idx)?.variadic {
            rest = rest.zip(value).map(|(mut parts, template)| {
                parts.extend(template.parts);
                parts
            });
        } else {
            slots[idx] = value;
        }
    }
    if let Some(parts) = rest.filter(|parts| !parts.is_empty()) {
        *slots.last_mut()? = Some(PathTemplate { parts });
    }
    Some(slots)
}
