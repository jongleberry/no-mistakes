use super::{shared, Ctx, ExprMap, Options};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, LogicalOperator, ObjectPropertyKind};
use oxc_span::GetSpan;

pub(super) struct WrittenCalls<'a> {
    pub(super) calls: Vec<&'a CallExpression<'a>>,
    pub(super) unconditional: Option<&'a CallExpression<'a>>,
}

/// An opaque spread may leave the last written storageState intact.
/// Only visit the named setting and objects spread into the same use.
pub(super) fn retain_written<'a>(
    options: &mut Options,
    value: &'a Expression<'a>,
    ctx: &Ctx<'_, '_>,
    bindings: &ExprMap<'a>,
    written: &std::collections::BTreeSet<String>,
) -> WrittenCalls<'a> {
    let mut calls = Vec::new();
    let unconditional = unconditional_call(value, ctx, bindings, written);
    let mut pending = vec![value];
    let mut seen = std::collections::BTreeSet::new();
    while let Some(value) = pending.pop() {
        let value = unwrap_ts_wrappers(shared::expression_value(value, bindings));
        if !seen.insert(value.span().start) {
            continue;
        }
        let object = match value {
            Expression::ObjectExpression(object) => object,
            Expression::ConditionalExpression(choice) => {
                pending.extend([&choice.consequent, &choice.alternate]);
                continue;
            }
            Expression::LogicalExpression(logical) => {
                if logical.operator != LogicalOperator::And {
                    pending.push(&logical.left);
                }
                pending.push(&logical.right);
                continue;
            }
            _ => {
                if !super::spread_omits_key(
                    value,
                    "storageState",
                    bindings,
                    written,
                    &super::device_names(ctx),
                    true,
                    &mut Default::default(),
                ) {
                    if let Expression::CallExpression(call) = value {
                        calls.push(call.as_ref());
                        continue;
                    }
                    options.storage_state.unread_line = Some(super::byte_offset_to_line(
                        ctx.source,
                        value.span().start as usize,
                    ));
                }
                continue;
            }
        };
        for property in object.properties.iter().rev() {
            match property {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    pending.push(&spread.argument);
                }
                ObjectPropertyKind::ObjectProperty(p)
                    if crate::ast::property_key_name(&p.key).as_deref() == Some("storageState") =>
                {
                    let value = unwrap_ts_wrappers(shared::expression_value(&p.value, bindings));
                    if let Some(path) = shared::optional_string(value, ctx.source)
                        .or_else(|| joined_path(value, ctx, bindings))
                    {
                        options.storage_state.paths.insert(path);
                    } else if !matches!(value, Expression::ObjectExpression(_))
                        && !super::is_undefined(value, ctx)
                    {
                        options.storage_state.unread_line =
                            Some(no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(
                                ctx.source,
                                p.span.start as usize,
                            ));
                    }
                    break;
                }
                ObjectPropertyKind::MethodProperty(p)
                    if crate::ast::property_key_name(&p.key).as_deref() == Some("storageState") =>
                {
                    break
                }
                _ => {}
            }
        }
    }
    WrittenCalls {
        calls,
        unconditional,
    }
}

fn unconditional_call<'a>(
    mut value: &'a Expression<'a>,
    ctx: &Ctx<'_, '_>,
    bindings: &ExprMap<'a>,
    written: &std::collections::BTreeSet<String>,
) -> Option<&'a CallExpression<'a>> {
    let devices = super::device_names(ctx);
    let mut seen = std::collections::BTreeSet::new();
    loop {
        value = unwrap_ts_wrappers(shared::expression_value(value, bindings));
        if !seen.insert(value.span().start) {
            return None;
        }
        match value {
            Expression::CallExpression(call) => return Some(call.as_ref()),
            Expression::ObjectExpression(object) => {
                let mut next = None;
                for property in object.properties.iter().rev() {
                    match property {
                        ObjectPropertyKind::ObjectProperty(p) => {
                            let name = crate::ast::property_key_name(&p.key)?;
                            if name == "storageState" {
                                return None;
                            }
                        }
                        ObjectPropertyKind::MethodProperty(p) => {
                            let name = crate::ast::property_key_name(&p.key)?;
                            if name == "storageState" {
                                return None;
                            }
                        }
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            if !super::spread_omits_key(
                                &spread.argument,
                                "storageState",
                                bindings,
                                written,
                                &devices,
                                true,
                                &mut Default::default(),
                            ) {
                                next = Some(&spread.argument);
                                break;
                            }
                        }
                    }
                }
                value = next?;
            }
            _ => return None,
        }
    }
}

/// Unlike a literal storageState, a join on __dirname is config-relative.
pub(super) fn joined_path<'a>(
    value: &'a Expression<'a>,
    ctx: &Ctx<'_, '_>,
    bindings: &ExprMap<'a>,
) -> Option<String> {
    let Expression::CallExpression(call) = value else {
        return None;
    };
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return None;
    };
    let Expression::Identifier(id) = &member.object else {
        return None;
    };
    let import = ctx.imports.get(id.name.as_str())?;
    if !matches!(import.source.as_str(), "path" | "node:path")
        || !matches!(import.imported.as_str(), "default" | "*")
        || ctx.reassigned.contains(id.name.as_str())
        || !matches!(member.property.name.as_str(), "join" | "resolve")
    {
        return None;
    }
    crate::integration_tests::test_config::jest::ast::root_dir::evaluate(
        value, bindings, ctx.source, ctx.path,
    )
}
