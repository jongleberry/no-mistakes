//! Reads the config a callback returns. A callback can branch on `mode` and can
//! change module values first, so only names it leaves alone count as proven.
use super::{objects, obscure_deadlines, read, shared, Config, Ctx, Scope, Want};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared_project_arrays::ModuleScope;
use anyhow::Result;
use objects::spread_keys::{may_set, ROOT_KEYS, TEST_KEYS};
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, Expression, FormalParameters, Function,
    FunctionBody, ObjectExpression, ObjectPropertyKind, Program, Statement,
};
use oxc_span::{GetSpan, Span};
use std::collections::BTreeSet;

mod effects;

/// Names whose value the caller or the callback body decides at runtime.
#[derive(Clone, Default)]
pub(super) struct Unstable(BTreeSet<String>);

impl Unstable {
    pub(super) fn of_module(program: &Program<'_>, ctx: &Ctx<'_, '_>) -> Self {
        Self(effects::changed_by_module(program, ctx))
    }

    /// The first value of a changed name proves nothing about the later one.
    pub(super) fn forget(&self, ctx: &mut Ctx<'_, '_>) {
        ctx.bindings.retain(|name, _| !self.contains(name));
    }

    pub(super) fn contains(&self, name: &str) -> bool {
        self.0.contains(name)
    }

    /// Whether a field that selects tests reads one of these names.
    pub(super) fn changes<'a>(&self, object: &ObjectExpression<'a>, ctx: &Ctx<'a, '_>) -> bool {
        !self.0.is_empty() && self.object_changes(object, ROOT_KEYS, ctx)
    }

    fn object_changes<'a>(
        &self,
        object: &ObjectExpression<'a>,
        keys: &[&str],
        ctx: &Ctx<'a, '_>,
    ) -> bool {
        object.properties.iter().any(|property| match property {
            ObjectPropertyKind::SpreadProperty(spread) => {
                may_set(&spread.argument, keys, &ctx.bindings) && self.reads(&spread.argument, ctx)
            }
            ObjectPropertyKind::MethodProperty(_) => false,
            ObjectPropertyKind::ObjectProperty(property)
                if effects::fields::is_exclude_list(property) =>
            {
                false
            }
            ObjectPropertyKind::ObjectProperty(property) => {
                let Some(key) = shared::property_key_name(&property.key) else {
                    return true;
                };
                match unwrap_ts_wrappers(&property.value) {
                    Expression::ObjectExpression(test) if key == "test" => {
                        self.object_changes(test, TEST_KEYS, ctx)
                    }
                    value => keys.contains(&key.as_str()) && self.reads(value, ctx),
                }
            }
        })
    }

    fn reads<'a>(&self, value: &Expression<'a>, ctx: &Ctx<'a, '_>) -> bool {
        let names = effects::mentioned(value, ctx);
        names.iter().any(|name| self.contains(name))
    }
}

pub(super) fn read_arrow(
    arrow: &ArrowFunctionExpression<'_>,
    scope: Scope<'_, '_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Config> {
    match &arrow.body {
        ArrowFunctionBody::FunctionBody(body) => {
            read_body(&arrow.params, body, arrow.span, scope, ctx)
        }
        body => {
            let value = body.to_expression();
            read_return(&arrow.params, None, value, scope, ctx)
        }
    }
}

pub(super) fn read_function(
    function: &Function<'_>,
    scope: Scope<'_, '_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Config> {
    match &function.body {
        Some(body) if !function.generator => {
            read_body(&function.params, body, function.span, scope, ctx)
        }
        _ => Ok(Config::unread(function.span)),
    }
}

fn read_body(
    params: &FormalParameters<'_>,
    body: &FunctionBody<'_>,
    span: Span,
    scope: Scope<'_, '_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Config> {
    let returned = body
        .statements
        .iter()
        .find_map(|statement| match statement {
            Statement::ReturnStatement(statement) => statement.argument.as_ref(),
            _ => None,
        });
    match returned {
        // Another `return` can give a different config.
        Some(value) if effects::return_count(body) == 1 => {
            read_return(params, Some(body), value, scope, ctx)
        }
        _ => Ok(Config::unread(span)),
    }
}

fn read_return(
    params: &FormalParameters<'_>,
    body: Option<&FunctionBody<'_>>,
    value: &Expression<'_>,
    scope: Scope<'_, '_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Config> {
    let mut unstable = Unstable(BTreeSet::from(["arguments".to_owned()]));
    let patterns = params.items.iter().map(|item| &item.pattern);
    let rest = params.rest.iter().map(|rest| &rest.rest.argument);
    for pattern in patterns.chain(rest) {
        for identifier in pattern.get_binding_identifiers() {
            unstable.0.insert(identifier.name.to_string());
        }
    }
    let mut bindings = ctx.bindings.clone();
    let mut imports = ctx.imports.clone();
    let mut functions = ctx.functions.clone();
    let locals = body.map(shared::function_body_bindings).unwrap_or_default();
    let declared = body.map(shared::declared_body_binding_names);
    // A destructured or unset local has no value to read.
    let unset = declared.into_iter().flatten();
    unstable
        .0
        .extend(unset.filter(|name| !locals.contains_key(name)));
    for name in unstable.0.iter().chain(locals.keys()) {
        bindings.remove(name);
        imports.remove(name);
        functions.remove(name);
    }
    let outer = scope.unstable.0.iter().cloned();
    unstable
        .0
        .extend(outer.filter(|name| !locals.contains_key(name)));
    bindings.extend(locals);
    let mut scoped = Ctx {
        is_test_object: ctx.is_test_object,
        source: ctx.source,
        bindings,
        module: Some(ctx.module.unwrap_or(ModuleScope {
            bindings: &ctx.bindings,
            imports: &ctx.imports,
            reassigned: &ctx.reassigned,
        })),
        functions,
        imports,
        resolver: ctx.resolver,
        path: ctx.path,
        seen: ctx.seen,
        local_seen: ctx.local_seen,
        object_seen: ctx.object_seen,
        reassigned: ctx.reassigned.clone(),
    };
    if let Some(body) = body {
        unstable.0.extend(effects::changed_names(body, &scoped));
        unstable.forget(&mut scoped);
    }
    let scope = Scope {
        unstable: &unstable,
        ..scope
    };
    let mut config = read(value, Want::Object, scope, &mut scoped)?;
    obscure_deadlines(&mut config.options, value.span(), &scoped);
    Ok(config)
}
