use super::{expression_object, member_chain, shared, Ctx};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use std::collections::BTreeSet;

/// Longer paths come only from an object that spreads a member of itself.
const LONGEST_PATH: usize = 8;

/// The names of the objects behind a value: `groups` and `presets` for `groups.unit` with
/// `const groups = { ...presets }`. Only the path to the value is followed, so a name that
/// another field uses, such as `coverage`, is not one of them.
pub(super) fn of_value(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> BTreeSet<String> {
    let mut holders = Holders::new(ctx);
    holders.value(value, &[]);
    holders.names
}

/// The same for an object that its module exports, or for a member of that object.
pub(super) fn of_object(
    object: &ObjectExpression<'_>,
    member: Option<&str>,
    ctx: &Ctx<'_, '_>,
) -> BTreeSet<String> {
    let path = member.map(str::to_owned).into_iter().collect::<Vec<_>>();
    let mut holders = Holders::new(ctx);
    for (name, value) in &ctx.bindings {
        let bound = expression_object(value, &ctx.bindings);
        if bound.is_some_and(|bound| bound.span == object.span) {
            holders.name(name, &path);
        }
    }
    holders.object(object, &path);
    holders.names
}

struct Holders<'c, 'a, 'r> {
    names: BTreeSet<String>,
    followed: BTreeSet<(String, Vec<String>)>,
    ctx: &'c Ctx<'a, 'r>,
}

impl<'c, 'a, 'r> Holders<'c, 'a, 'r> {
    fn new(ctx: &'c Ctx<'a, 'r>) -> Self {
        Self {
            names: BTreeSet::new(),
            followed: BTreeSet::new(),
            ctx,
        }
    }

    fn value(&mut self, value: &Expression<'_>, path: &[String]) {
        match unwrap_ts_wrappers(value) {
            Expression::Identifier(identifier) => self.name(identifier.name.as_str(), path),
            Expression::StaticMemberExpression(member) => {
                if let Some((root, mut chain)) = member_chain(member) {
                    chain.extend_from_slice(path);
                    self.name(&root, &chain);
                }
            }
            // The object reader takes the first argument, as in `Object.freeze(shared)`.
            Expression::CallExpression(call) => {
                let first = call.arguments.first();
                if let Some(argument) = first.and_then(|item| item.as_expression()) {
                    self.value(argument, path);
                }
            }
            Expression::ObjectExpression(object) => self.object(object, path),
            _ => {}
        }
    }

    fn name(&mut self, name: &str, path: &[String]) {
        let step = (name.to_owned(), path.to_vec());
        if path.len() > LONGEST_PATH || !self.followed.insert(step) {
            return;
        }
        self.names.insert(name.to_owned());
        if let Some(value) = self.ctx.bindings.get(name).copied() {
            self.value(value, path);
        }
    }

    fn object(&mut self, object: &ObjectExpression<'_>, path: &[String]) {
        for property in &object.properties {
            match property {
                ObjectPropertyKind::SpreadProperty(spread) => self.value(&spread.argument, path),
                ObjectPropertyKind::ObjectProperty(property) => {
                    let key = shared::property_key_name(&property.key);
                    match path.split_first() {
                        // A computed key can be the member too.
                        Some((member, rest)) if key.as_ref().is_none_or(|key| key == member) => {
                            self.value(&property.value, rest);
                        }
                        None if matches!(key.as_deref(), Some("test" | "projects")) => {
                            self.value(&property.value, &[]);
                        }
                        _ => {}
                    }
                }
                ObjectPropertyKind::MethodProperty(_) => {}
            }
        }
    }
}
