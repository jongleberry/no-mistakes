//! Collects the names that decide which tests a config owns. A name that only
//! another field reads, such as `env`, `retry` or `reporters`, is left out at
//! every depth, because it cannot change that.
use super::super::calls;
use super::effects::{fields::is_exclude_list, mentioned};
use super::objects::spread_keys::{may_set, ROOT_KEYS, TEST_KEYS};
use super::{shared, Ctx};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrayExpressionElement, ArrowFunctionBody, Expression, FunctionBody, ObjectExpression,
    ObjectPropertyKind, Statement,
};
use std::collections::{BTreeMap, BTreeSet};

/// Where in the config a value is used.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    /// The exported config, or one entry of `projects`.
    Config,
    /// Its `test` object.
    Test,
    /// The `projects` array.
    Projects,
}

impl Place {
    /// An inline project can hold the fields of `test` directly.
    fn selects(self, key: &str) -> bool {
        TEST_KEYS.contains(&key) || (self == Self::Config && ROOT_KEYS.contains(&key))
    }

    fn can_come_from(self, spread: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
        may_set(spread, TEST_KEYS, &ctx.bindings)
            || (self == Self::Config && may_set(spread, ROOT_KEYS, &ctx.bindings))
    }
}

pub(super) fn selecting_names<'a>(
    config: &'a ObjectExpression<'a>,
    ctx: &Ctx<'a, '_>,
) -> BTreeSet<String> {
    let mut selecting = Selecting {
        names: BTreeSet::new(),
        followed: BTreeSet::new(),
        locals: BTreeMap::new(),
        ctx,
    };
    selecting.object(config, Place::Config);
    selecting.names
}

struct Selecting<'a, 'c, 'r> {
    names: BTreeSet<String>,
    followed: BTreeSet<(String, Place)>,
    /// Values declared inside the callback of a project entry.
    locals: BTreeMap<String, &'a Expression<'a>>,
    ctx: &'c Ctx<'a, 'r>,
}

impl<'a> Selecting<'a, '_, '_> {
    fn object(&mut self, object: &'a ObjectExpression<'a>, place: Place) {
        for property in &object.properties {
            match property {
                ObjectPropertyKind::SpreadProperty(spread) => {
                    if place.can_come_from(&spread.argument, self.ctx) {
                        self.value(&spread.argument, place);
                    }
                }
                // A computed key that is not read is reported on its own.
                ObjectPropertyKind::ObjectProperty(property) if !is_exclude_list(property) => {
                    match shared::property_key_name(&property.key).as_deref() {
                        Some("test") if place == Place::Config => {
                            self.value(&property.value, Place::Test);
                        }
                        Some("projects") => self.value(&property.value, Place::Projects),
                        Some(key) if place.selects(key) => self.mention(&property.value),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }

    fn value(&mut self, value: &'a Expression<'a>, place: Place) {
        match unwrap_ts_wrappers(value) {
            Expression::ObjectExpression(object) if place != Place::Projects => {
                self.object(object, place);
            }
            Expression::ArrayExpression(entries) if place == Place::Projects => {
                for entry in &entries.elements {
                    match entry {
                        ArrayExpressionElement::SpreadElement(spread) => {
                            self.value(&spread.argument, place);
                        }
                        entry => {
                            if let Some(entry) = entry.as_expression() {
                                self.value(entry, Place::Config);
                            }
                        }
                    }
                }
            }
            Expression::Identifier(identifier) => {
                let name = identifier.name.as_str();
                if self.followed.insert((name.to_owned(), place)) {
                    match self.bound(name) {
                        Some(bound) => {
                            self.names.insert(name.to_owned());
                            self.value(bound, place);
                        }
                        // An import, or a declared function with its own reads.
                        None => self.mention(value),
                    }
                }
            }
            Expression::CallExpression(call)
                if place == Place::Config
                    && calls::role(&call.callee, None, self.ctx).is_some() =>
            {
                for argument in call
                    .arguments
                    .iter()
                    .filter_map(|item| item.as_expression())
                {
                    self.value(argument, place);
                }
            }
            Expression::ArrowFunctionExpression(arrow) if place == Place::Config => {
                match &arrow.body {
                    ArrowFunctionBody::FunctionBody(body) => self.returned(body),
                    body => self.value(body.to_expression(), place),
                }
            }
            Expression::FunctionExpression(function) if place == Place::Config => {
                if let Some(body) = &function.body {
                    self.returned(body);
                }
            }
            other => self.mention(other),
        }
    }

    fn returned(&mut self, body: &'a FunctionBody<'a>) {
        self.locals.extend(shared::function_body_bindings(body));
        for statement in &body.statements {
            if let Statement::ReturnStatement(statement) = statement {
                if let Some(value) = &statement.argument {
                    self.value(value, Place::Config);
                }
            }
        }
    }

    /// Every name in this value can change which tests run.
    fn mention(&mut self, value: &Expression<'a>) {
        for name in mentioned(value, self.ctx) {
            let local = self.locals.get(&name).copied();
            if self.names.insert(name) {
                if let Some(local) = local {
                    self.mention(local);
                }
            }
        }
    }

    fn bound(&self, name: &str) -> Option<&'a Expression<'a>> {
        let local = self.locals.get(name).copied();
        local.or_else(|| self.ctx.bindings.get(name).copied())
    }
}
