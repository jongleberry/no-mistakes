use super::{member_chain, Ctx};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectPropertyKind};
use std::collections::BTreeSet;

/// The names of the objects behind a value: `groups` and `presets` for `groups.unit` with
/// `const groups = { ...presets }`. A list inside such an object is not one of them.
pub(super) fn of_value(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    follow(value, ctx, &mut names);
    names
}

fn follow(value: &Expression<'_>, ctx: &Ctx<'_, '_>, names: &mut BTreeSet<String>) {
    match unwrap_ts_wrappers(value) {
        Expression::Identifier(identifier) => follow_name(identifier.name.as_str(), ctx, names),
        Expression::StaticMemberExpression(member) => {
            if let Some((root, _)) = member_chain(member) {
                follow_name(&root, ctx, names);
            }
        }
        Expression::ObjectExpression(object) => {
            for property in &object.properties {
                match property {
                    ObjectPropertyKind::SpreadProperty(spread) => {
                        follow(&spread.argument, ctx, names);
                    }
                    ObjectPropertyKind::ObjectProperty(property) => {
                        follow(&property.value, ctx, names);
                    }
                    ObjectPropertyKind::MethodProperty(_) => {}
                }
            }
        }
        _ => {}
    }
}

fn follow_name(name: &str, ctx: &Ctx<'_, '_>, names: &mut BTreeSet<String>) {
    let bound = ctx.bindings.get(name).copied();
    let holds = match bound.map(|value| unwrap_ts_wrappers(value)) {
        Some(value) => matches!(
            value,
            Expression::ObjectExpression(_)
                | Expression::CallExpression(_)
                | Expression::Identifier(_)
                | Expression::StaticMemberExpression(_)
        ),
        None => ctx.imports.contains_key(name),
    };
    if holds && names.insert(name.to_owned()) {
        if let Some(value) = bound {
            follow(value, ctx, names);
        }
    }
}
