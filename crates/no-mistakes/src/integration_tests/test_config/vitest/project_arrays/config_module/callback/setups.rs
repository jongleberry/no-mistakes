use super::{Config, Ctx, Expression, GetSpan};
use crate::integration_tests::test_config::vitest::modules::declaration;
use crate::integration_tests::types::VitestSetupField::{GlobalSetup, SetupFiles};

/// The initial list remains useful, but a callback can append or replace entries
/// even when it returns a project with an initially empty setup list.
pub(super) fn retain_unread(config: &mut Config, value: &Expression<'_>, ctx: &Ctx<'_, '_>) {
    let line = crate::codebase::ts_source::line_number(ctx.source, value.span().start) as u32;
    for options in std::iter::once(&mut config.options).chain(&mut config.projects.options) {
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
            if let Some(entries) = list {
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
