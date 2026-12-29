use super::{expression_options, shared, Ctx, FunctionBody, Options, Statement};
use crate::integration_tests::test_config::shared_project_arrays::static_initializer::body_has_uncertain_statements;
use anyhow::Result;
use oxc_ast::ast::{ObjectExpression, ObjectPropertyKind, Program};
use oxc_span::GetSpan;

pub(super) fn unresolved_entry() -> Options {
    Options {
        unresolved_entry: true,
        ..Options::default()
    }
}

/// Whether this project can own tests that were not read.
pub(super) fn is_incomplete(project: &Options) -> bool {
    project.unresolved_entry
        || project.incomplete_projects
        || project.hidden_fields
        || project.misses_tests()
        || project.unread_exclude
}

/// Drops the entries that were not read and tells whether every entry was. When another
/// entry was read, a possible project stands in for them.
pub(in crate::integration_tests::test_config::vitest) fn finish_project_options(
    mut options: Vec<Options>,
) -> (Vec<Options>, bool) {
    let complete = !options.iter().any(is_incomplete);
    super::config_module::keep_unread_entries(&mut options);
    options.retain(|option| !option.unresolved_entry);
    (options, complete)
}

pub(super) fn finish_project_list(
    list: super::root_spreads::ProjectList,
) -> (Vec<Options>, bool, bool) {
    let (options, complete) = finish_project_options(list.options);
    (options, complete, list.explicit)
}

pub(super) fn body_return_options(
    body: &FunctionBody<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Vec<Options>> {
    let uncertain = body_has_uncertain_statements(body, ctx);
    let body_bindings = shared::function_body_bindings(body);
    let declared = shared::declared_body_binding_names(body);
    let mut options = if !body_bindings.is_empty() || !declared.is_empty() {
        let mut bindings = ctx.bindings.clone();
        let mut imports = ctx.imports.clone();
        for name in &declared {
            bindings.remove(name);
            imports.remove(name);
        }
        bindings.extend(body_bindings);
        let mut scoped = Ctx {
            project_base: ctx.project_base.clone(),
            test_scope: ctx.test_scope,
            source: ctx.source,
            bindings,
            module: Some(ctx.module.unwrap_or(
                crate::integration_tests::test_config::shared_project_arrays::ModuleScope {
                    bindings: &ctx.bindings,
                    imports: &ctx.imports,
                    reassigned: &ctx.reassigned,
                },
            )),
            functions: ctx.functions.clone(),
            imports,
            resolver: ctx.resolver,
            path: ctx.path,
            seen: ctx.seen,
            local_seen: ctx.local_seen,
            object_seen: ctx.object_seen,
            reassigned: ctx.reassigned.clone(),
        };
        body_return_options_without_locals(body, &mut scoped)?
    } else {
        body_return_options_without_locals(body, ctx)?
    };
    if uncertain {
        options.push(unresolved_entry());
    }
    Ok(options)
}

fn body_return_options_without_locals(
    body: &FunctionBody<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Vec<Options>> {
    for statement in &body.statements {
        let Statement::ReturnStatement(return_statement) = statement else {
            continue;
        };
        let Some(argument) = &return_statement.argument else {
            continue;
        };
        return expression_options(argument, ctx);
    }
    Ok(Vec::new())
}

/// Where a config declares its projects, or its `test` object when it has none.
pub(super) fn project_offset(root_object: &ObjectExpression<'_>) -> u32 {
    root_object
        .properties
        .iter()
        .rev()
        .find_map(|property| match property {
            ObjectPropertyKind::ObjectProperty(p)
                if shared::property_key_name(&p.key).as_deref() == Some("test") =>
            {
                let test_span = p.value.span().start;
                if let oxc_ast::ast::Expression::ObjectExpression(test) =
                    crate::codebase::ts_source::unwrap_ts_wrappers(&p.value)
                {
                    let projects_span =
                        test.properties.iter().rev().find_map(|field| match field {
                            ObjectPropertyKind::ObjectProperty(field)
                                if shared::property_key_name(&field.key).as_deref()
                                    == Some("projects") =>
                            {
                                Some(field.value.span().start)
                            }
                            _ => None,
                        });
                    return Some(projects_span.unwrap_or(test_span));
                }
                Some(test_span)
            }
            _ => None,
        })
        .unwrap_or(root_object.span().start)
}

pub(in crate::integration_tests::test_config::vitest) fn workspace_project_line(
    program: &Program<'_>,
    source: &str,
) -> u32 {
    let start = program
        .body
        .iter()
        .find_map(|statement| match statement {
            Statement::ExportDefaultDeclaration(export) => Some(export.span.start),
            _ => None,
        })
        .unwrap_or(0);
    line_for_offset(source, start)
}

pub(in crate::integration_tests::test_config::vitest) fn line_for_offset(
    source: &str,
    offset: u32,
) -> u32 {
    source[..offset as usize]
        .bytes()
        .filter(|b| *b == b'\n')
        .count() as u32
        + 1
}
