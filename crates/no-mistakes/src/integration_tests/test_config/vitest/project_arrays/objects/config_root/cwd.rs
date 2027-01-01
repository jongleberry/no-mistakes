use super::{
    is_global, node_function, resolve_element_string, unwrap_ts_wrappers, Ctx, Expression, PathBuf,
};

/// Keep the suffix relative until the command's working directory is known.
pub(in super::super) fn cwd_path<'a>(
    value: &'a Expression<'a>,
    ctx: &Ctx<'a, '_>,
) -> Option<PathBuf> {
    let mut value = value;
    let mut suffixes = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    loop {
        match unwrap_ts_wrappers(value) {
            Expression::Identifier(name) => {
                let name = name.name.as_str();
                if !seen.insert(name) || ctx.reassigned.contains(name) {
                    return None;
                }
                value = ctx.bindings.get(name)?;
            }
            Expression::CallExpression(call) => {
                if matches!(&call.callee, Expression::StaticMemberExpression(member)
                    if member.object.is_specific_id("process") && member.property.name == "cwd"
                    && is_global("process",ctx) && call.arguments.is_empty())
                {
                    break;
                }
                let ("path", function @ ("join" | "resolve")) = node_function(&call.callee, ctx)?
                else {
                    return None;
                };
                let (first, rest) = call.arguments.split_first()?;
                for arg in rest.iter().rev() {
                    let part = resolve_element_string(arg.as_expression()?, ctx)?;
                    suffixes.push(if function == "join" {
                        part.trim_start_matches('/').to_owned()
                    } else {
                        part
                    });
                }
                value = first.as_expression()?;
            }
            Expression::TemplateLiteral(template) => {
                let [base] = template.expressions.as_slice() else {
                    return None;
                };
                let [start, end] = template.quasis.as_slice() else {
                    return None;
                };
                if !start.value.raw.is_empty() {
                    return None;
                }
                let suffix = end.value.cooked.as_ref()?.as_str()?;
                if !suffix.is_empty() {
                    suffix.strip_prefix('/')?;
                    suffixes.push(suffix.trim_start_matches('/').to_owned());
                }
                value = base;
            }
            _ => return None,
        }
    }
    Some(suffixes.into_iter().rev().collect())
}
