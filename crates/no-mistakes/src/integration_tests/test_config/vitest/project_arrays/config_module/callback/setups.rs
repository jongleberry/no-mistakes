use super::{Config, Ctx, Expression, GetSpan};
use crate::integration_tests::test_config::vitest::modules::declaration;
use crate::integration_tests::types::VitestSetupField::{GlobalSetup, SetupFiles};
use oxc_ast::ast::{AssignmentTarget, FunctionBody};
use oxc_ast_visit::{walk, Visit};

/// The initial list remains useful, but a callback can append or replace entries
/// even when it returns a project with an initially empty setup list.
pub(super) fn retain_unread(
    config: &mut Config,
    body: &FunctionBody<'_>,
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    changes: impl Fn(fn(&str) -> bool) -> bool,
) {
    let line = crate::codebase::ts_source::line_number(ctx.source, value.span().start) as u32;
    // A call can mutate an existing container (fix(config)), but it cannot
    // reach a fresh literal in the return through an unrelated include list.
    let setup = changes(|key| matches!(key, "test" | "projects" | "setupFiles"));
    let global = changes(|key| matches!(key, "test" | "projects" | "globalSetup"));
    let mut additions = Additions::default();
    additions.visit_function_body(body);
    for options in std::iter::once(&mut config.options).chain(&mut config.projects.options) {
        for (changed, field, list, cleared) in [
            (
                setup,
                SetupFiles,
                &mut options.setup_files,
                &mut options.setup_files_cleared,
            ),
            (
                global,
                GlobalSetup,
                &mut options.global_setup,
                &mut options.global_setup_cleared,
            ),
        ] {
            if changed && (list.is_some() || additions.fields.contains(field.as_str())) {
                *cleared = false;
                list.get_or_insert_default()
                    .push(declaration(field, ctx.path, line, None));
                crate::integration_tests::runner_config::record_vitest_pattern_gap(
                    ctx.path,
                    field.as_str(),
                );
            }
        }
    }
}

// A write can introduce a field missing from the literal. A write to an unrelated
// field on the same object does not, by itself, introduce a setup dependency.
#[derive(Default)]
struct Additions {
    fields: std::collections::BTreeSet<String>,
}
impl<'a> Visit<'a> for Additions {
    fn visit_assignment_target(&mut self, target: &AssignmentTarget<'a>) {
        match target {
            AssignmentTarget::StaticMemberExpression(member) => {
                self.fields.insert(member.property.name.to_string());
            }
            AssignmentTarget::ComputedMemberExpression(member) => {
                if let Expression::StringLiteral(key) = &member.expression {
                    self.fields.extend(key.value.as_str().map(str::to_owned));
                }
            }
            _ => {}
        }
        walk::walk_assignment_target(self, target);
    }
}

pub(in super::super) fn module_writes<'a>(
    config: &mut Config,
    object: &'a oxc_ast::ast::ObjectExpression<'a>,
    unstable: &super::Unstable,
    ctx: &Ctx<'a, '_>,
) {
    use super::shared::property_expression_deep;
    let test = property_expression_deep(object, "test", &ctx.bindings)
        .and_then(|value| super::objects::expression_object(value, &ctx.bindings))
        .unwrap_or(object);
    // A write through the projects array can reach every inline include.
    // A write to one project's own list is already scoped by settle_lists.
    let projects = property_expression_deep(test, "projects", &ctx.bindings)
        .and_then(|value| super::effects::imported::array(value, ctx));
    if projects.is_some_and(|target| {
        unstable.changed.iter().any(|name| {
            ctx.bindings
                .get(name)
                .and_then(|value| super::effects::imported::array(value, ctx))
                == Some(target)
        })
    }) {
        for project in &mut config.projects.options {
            project.include_gap.unread = true;
        }
    }
    let options = &mut config.options;
    for (field, list, cleared) in [
        (
            SetupFiles,
            &mut options.setup_files,
            &mut options.setup_files_cleared,
        ),
        (
            GlobalSetup,
            &mut options.global_setup,
            &mut options.global_setup_cleared,
        ),
    ] {
        let Some(value) = property_expression_deep(test, field.as_str(), &ctx.bindings) else {
            continue;
        };
        if unstable
            .changed
            .is_disjoint(&super::effects::mentioned(value, ctx))
        {
            continue;
        }
        let line = crate::codebase::ts_source::line_number(ctx.source, value.span().start) as u32;
        *cleared = false;
        list.get_or_insert_default()
            .push(declaration(field, ctx.path, line, None));
        crate::integration_tests::runner_config::record_vitest_pattern_gap(
            ctx.path,
            field.as_str(),
        );
    }
}
