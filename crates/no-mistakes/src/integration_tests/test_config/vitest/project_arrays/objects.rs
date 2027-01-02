use super::{shared, Ctx, ExprMap, Options};
use crate::integration_tests::test_config::deadlines;
use crate::integration_tests::test_config::shared_project_arrays::object_calls::{
    self as calls, ObjectCallOps,
};
use crate::integration_tests::test_config::shared_project_arrays::static_initializer::source::spread_has_getter;
use crate::integration_tests::test_config::vitest::options::VitestAliases;
use crate::integration_tests::test_config::vitest::{modules, Extends};
use crate::integration_tests::types::DeadlineUnknownReason;
use crate::integration_tests::types::VitestSetupField;
use anyhow::Result;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use oxc_span::GetSpan;
use std::collections::BTreeSet;
mod concurrent;
mod config_extends;
pub(in crate::integration_tests::test_config::vitest) mod config_root;
mod dynamic_triggers;
mod exports;
use crate::integration_tests::test_config::shared_project_arrays::object_members::{
    self as members, ObjectMemberOps,
};
mod merge;
mod module_candidates;
mod object_expressions;
mod pattern_arrays;
mod plugin;
mod properties;
mod property_options;
mod setup_dependencies;
mod setup_imports;
mod setup_paths;
pub(super) mod spread_keys;
mod static_members;
mod workers_inputs;
use config_extends::resolve_config_extends;
use merge::merge_options;
pub(super) use object_expressions::{expression_object_options, unprove_deadlines};
use object_expressions::{imported_options, spread_options};
use pattern_arrays::sources;
pub(super) use pattern_arrays::sources::changes_export;
use setup_dependencies::setup_dependencies;
pub(in crate::integration_tests::test_config) use workers_inputs::{
    WorkersPluginInputs, WorkersPoolInputs,
};

fn object_call_ops() -> ObjectCallOps<Options> {
    ObjectCallOps {
        expression_object_options,
        import_bindings: super::import_bindings,
        mark_uncertain: Some(|options| match options {
            Some(mut options) => {
                options.incomplete_projects = true;
                options
            }
            None => super::function_returns::unresolved_entry(),
        }),
        exclude_written_objects: false,
    }
}

fn object_member_ops() -> ObjectMemberOps<Options> {
    ObjectMemberOps {
        expression_object,
        project_options,
        imported_options,
        add_export: |options, object, member, ctx| {
            sources::add_export_holders(options, object, Some(member), ctx);
        },
        add_reexport: sources::add_reexport_holders,
        import_bindings: super::import_bindings,
        default_identifier_reexport: true,
        exclude_written_objects: false,
    }
}

pub(super) fn project_options(
    object: &ObjectExpression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Options> {
    parse_options(object, ctx)
}

pub(super) fn expression_object<'a>(
    expression: &'a Expression<'a>,
    bindings: &ExprMap<'a>,
) -> Option<&'a ObjectExpression<'a>> {
    let mut seen = BTreeSet::new();
    shared::expression_config_object(expression, bindings, &mut seen)
}

fn parse_options(object: &ObjectExpression<'_>, ctx: &mut Ctx<'_, '_>) -> Result<Options> {
    let mut options = Options::default();
    // Vitest treats setup fields as test-scoped whenever a nested `test`
    // object exists, regardless of declaration order.
    let nested_test = object.properties.iter().any(|property| {
        matches!(property, ObjectPropertyKind::ObjectProperty(property)
            if shared::property_key_name(&property.key).as_deref() == Some("test"))
            || matches!(property, ObjectPropertyKind::MethodProperty(property)
            if shared::property_key_name(&property.key).as_deref() == Some("test"))
    });
    for (index, property) in object.properties.iter().enumerate() {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                property_options::apply_property(&mut options, property, nested_test, ctx)?;
                if shared::property_key_name(&property.key).is_none() {
                    obscure_aliases(&mut options, ctx, None);
                    options.replaced_fields |= spread_keys::follows_fields(object, index, ctx);
                }
            }
            ObjectPropertyKind::MethodProperty(property) => {
                if shared::property_key_name(&property.key).is_none() {
                    obscure_aliases(&mut options, ctx, None);
                }
                property_options::apply_method_property(&mut options, property, nested_test, ctx);
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                let getter_spread = spread_has_getter(&spread.argument, &ctx.bindings);
                match spread_options(&spread.argument, ctx)? {
                    Some(imported) if !imported.unresolved_entry => {
                        merge_options(&mut options, imported);
                        options.incomplete_projects |= getter_spread;
                    }
                    unresolved => {
                        obscure_aliases(&mut options, ctx, Some(&spread.argument));
                        spread_keys::conditional_modules(&mut options, spread, ctx);
                        options.incomplete_projects |= unresolved.is_some() || getter_spread;
                        if spread_keys::hides_fields(object, index, spread, ctx) {
                            options.hidden_fields = true;
                            options.hidden_root |=
                                spread_keys::hides_root(object, index, spread, ctx);
                            options.replaced_fields |=
                                spread_keys::replaces_fields(object, index, ctx);
                        }
                        options.concurrent = Some(true);
                        deadlines::obscure(
                            &mut options.deadlines,
                            ctx.path,
                            spread.span(),
                            DeadlineUnknownReason::OpaqueSpread,
                            true,
                        );
                        if !ctx.test_scope.is_nested() {
                            options.extends = Some(Extends::Unknown {
                                path: ctx.path.to_path_buf(),
                                span: Some((spread.span.start, spread.span.end)),
                            });
                            options.deadline_extends = options.extends.clone();
                        }
                    }
                }
            }
        }
    }
    if let Some(Extends::Unknown { path, span }) = &options.deadline_extends {
        options.concurrent.get_or_insert(true);
        let declaration = deadlines::unknown(
            DeadlineUnknownReason::UnresolvedInheritance,
            path,
            span.map(|(start, end)| oxc_span::Span::new(start, end)),
        );
        if options.deadlines.case.is_none() {
            options.deadlines.case = Some(declaration.clone());
        }
        if options.deadlines.hook.is_none() {
            options.deadlines.hook = Some(declaration);
        }
    }
    resolve_config_extends(&mut options, ctx)?;
    Ok(options)
}

// Apply in object order so later explicit fields can settle each policy independently.
fn obscure_aliases(options: &mut Options, ctx: &Ctx<'_, '_>, spread: Option<&Expression<'_>>) {
    let may_set =
        |key| spread.is_none_or(|value| spread_keys::may_set(value, &[key], &ctx.bindings));
    if !ctx.test_scope.is_nested() && (may_set("resolve") || may_set("ssr")) {
        options.conditions.unknown = true;
    }
    if !ctx.test_scope.is_nested() && may_set("resolve") {
        options.aliases = VitestAliases::unknown();
    }
    if may_set(if ctx.test_scope.is_nested() {
        "alias"
    } else {
        "test"
    }) {
        options.test_aliases = VitestAliases::unknown();
    }
}

fn unread_module(options: &mut Options, name: Option<&str>, start: u32, ctx: &Ctx<'_, '_>) {
    if let Some(field) = modules::field(name) {
        let line = crate::codebase::ts_source::line_number(ctx.source, start) as u32;
        options.modules.insert(
            field,
            vec![modules::declaration(field, ctx.path, line, None)],
        );
    }
}
