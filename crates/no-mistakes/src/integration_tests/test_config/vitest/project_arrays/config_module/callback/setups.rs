use super::{Config, Ctx, Expression, GetSpan};
use crate::integration_tests::test_config::vitest::modules::declaration;
use crate::integration_tests::types::VitestSetupField::{GlobalSetup, SetupFiles};

/// The initial list remains useful, but a callback can append or replace entries
/// even when it returns a project with an initially empty setup list.
pub(super) fn retain_unread(
    config: &mut Config,
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
    changes: impl Fn(fn(&str) -> bool) -> bool,
) {
    let line = crate::codebase::ts_source::line_number(ctx.source, value.span().start) as u32;
    // A call can mutate an existing container (fix(config)), but it cannot
    // reach a fresh literal in the return through an unrelated include list.
    let setup = changes(|key| matches!(key, "test" | "projects" | "setupFiles"));
    let global = changes(|key| matches!(key, "test" | "projects" | "globalSetup"));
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
            if let (true, Some(entries)) = (changed, list) {
                *cleared = false;
                entries.push(declaration(field, ctx.path, line, None));
                crate::integration_tests::runner_config::record_vitest_pattern_gap(
                    ctx.path,
                    field.as_str(),
                );
            }
        }
    }
}
