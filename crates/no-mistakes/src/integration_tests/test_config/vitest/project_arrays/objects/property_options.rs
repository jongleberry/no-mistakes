use super::properties::merge_property;
use super::{
    deadlines, expression_object_options, merge_options, shared, Ctx, DeadlineUnknownReason,
    Extends, Options,
};
use crate::integration_tests::test_config::vitest::options::VitestAliases;
use anyhow::Result;
use oxc_ast::ast::{ObjectMethodProperty, ObjectProperty};
use oxc_span::GetSpan;
pub(super) fn apply_property(
    options: &mut Options,
    property: &ObjectProperty<'_>,
    nested_test: bool,
    ctx: &mut Ctx<'_, '_>,
) -> Result<()> {
    let name = shared::property_key_name(&property.key);
    if property.key.is_computed() && name.is_none() {
        options.hidden_fields = true;
        options.hidden_root = true;
        options.concurrent = Some(true);
        deadlines::obscure(
            &mut options.deadlines,
            ctx.path,
            property.span(),
            DeadlineUnknownReason::ComputedProperty,
            true,
        );
        options.extends = Some(Extends::Unknown {
            path: ctx.path.to_path_buf(),
            span: Some((property.span.start, property.span.end)),
        });
        if !ctx.test_scope.is_nested() {
            options.deadline_extends = options.extends.clone();
        }
        return Ok(());
    }
    if name.as_deref() == Some("test") {
        replace_test_object(options, property, ctx)?;
        return Ok(());
    }
    let nested_test_scope = nested_test || options.nested_test_scope;
    let property_name = name.as_deref().unwrap_or_default();
    merge_property(
        options,
        name.clone(),
        &property.value,
        nested_test_scope,
        ctx,
    )
    .map_err(|error| {
        let property_name = if ctx.test_scope.is_nested() {
            format!("test.{property_name}")
        } else {
            property_name.to_string()
        };
        let line = crate::codebase::ts_source::line_number(ctx.source, property.span.start);
        crate::codebase::check_outcome::CheckInputFailure {
            file: Some(ctx.path.to_path_buf()),
            property: Some(property_name.clone()),
            message: format!("{}:{line}: {property_name}: {error:#}", ctx.path.display()),
        }
    })?;
    Ok(())
}
pub(super) fn apply_method_property(
    options: &mut Options,
    property: &ObjectMethodProperty<'_>,
    nested_test: bool,
    ctx: &Ctx<'_, '_>,
) {
    let name = shared::property_key_name(&property.key);
    if property.key.is_computed() && name.is_none() {
        options.concurrent = Some(true);
        deadlines::obscure(
            &mut options.deadlines,
            ctx.path,
            property.span(),
            DeadlineUnknownReason::ComputedProperty,
            true,
        );
        options.extends = Some(Extends::Unknown {
            path: ctx.path.to_path_buf(),
            span: Some((property.span.start, property.span.end)),
        });
        if !ctx.test_scope.is_nested() {
            options.deadline_extends = options.extends.clone();
        }
        return;
    }
    apply_accessor(options, property, name.as_deref(), nested_test, ctx);
}

fn apply_accessor(
    options: &mut Options,
    property: &ObjectMethodProperty<'_>,
    name: Option<&str>,
    nested_test: bool,
    ctx: &Ctx<'_, '_>,
) {
    options.conditions.unknown |=
        matches!(name, Some("ssr" | "resolve" | "browser" | "environment"));
    match name {
        Some("dir") if ctx.test_scope.is_nested() => options.discovery_dir = Some(Err(())),
        Some("alias") if ctx.test_scope.is_nested() => {
            let line =
                crate::codebase::ts_source::line_number(ctx.source, property.span.start) as u32;
            options.test_aliases =
                VitestAliases::unknown_at(ctx.path.to_path_buf(), line, "test.alias");
        }
        Some("resolve") if !ctx.test_scope.is_nested() => {
            let line =
                crate::codebase::ts_source::line_number(ctx.source, property.span.start) as u32;
            options.aliases = VitestAliases::unknown_at(ctx.path.to_path_buf(), line, "resolve");
        }
        Some("sequence") if !nested_test => options.concurrent = Some(true),
        Some("testTimeout") if !nested_test => {
            options.deadlines.case = Some(deadlines::unknown(
                DeadlineUnknownReason::Accessor,
                ctx.path,
                Some(property.span()),
            ));
        }
        Some("hookTimeout") if !nested_test => {
            options.deadlines.hook = Some(deadlines::unknown(
                DeadlineUnknownReason::Accessor,
                ctx.path,
                Some(property.span()),
            ));
        }
        Some("test") => {
            options.clear_test_root();
            options.discovery_dir = Some(Err(()));
            options.conditions.unknown = true;
            options.test_aliases = VitestAliases::unknown_silent();
            options.concurrent = Some(true);
            options.nested_test_scope = true;
            deadlines::obscure(
                &mut options.deadlines,
                ctx.path,
                property.span(),
                DeadlineUnknownReason::Accessor,
                true,
            );
        }
        Some("extends") => {
            options.extends = Some(Extends::Unknown {
                path: ctx.path.to_path_buf(),
                span: Some((property.span.start, property.span.end)),
            });
        }
        _ if !nested_test => super::unread_module(options, name, property.span.start, ctx),
        _ => {}
    }
    if name == Some("extends") && !ctx.test_scope.is_nested() {
        options.deadline_extends = options.extends.clone();
    }
}

fn replace_test_object(
    options: &mut Options,
    property: &ObjectProperty<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<()> {
    let was_test_object = ctx.test_scope;
    ctx.test_scope = crate::integration_tests::test_config::shared_project_arrays::TestScope::Test;
    let parsed = expression_object_options(&property.value, ctx);
    ctx.test_scope = was_test_object;
    match parsed? {
        Some(mut test_options) if !test_options.unresolved_entry => {
            options.clear_replaced_test_fields();
            options.concurrent = None;
            // SDK extends is an outer project field, never test.extends.
            test_options.deadline_extends = None;
            test_options.nested_test_scope = true;
            merge_options(options, test_options);
        }
        _ => {
            options.clear_replaced_test_fields();
            options.conditions.unknown = true;
            options.test_aliases = VitestAliases::unknown_silent();
            options.incomplete_projects = true;
            options.concurrent = Some(true);
            options.nested_test_scope = true;
            deadlines::obscure(
                &mut options.deadlines,
                ctx.path,
                property.value.span(),
                DeadlineUnknownReason::OpaqueTestObject,
                true,
            );
        }
    }
    Ok(())
}
