use super::function_returns::{finish_project_list, unresolved_entry};
use super::{config_module, with_program_ctx, Options};
use crate::codebase::ts_resolver::ImportResolution;
use anyhow::Result;
use oxc_ast::ast::Program;
use std::path::Path;

/// The config a runner config file exports, with its own options and projects.
pub(in crate::integration_tests::test_config::vitest) struct RootConfig {
    pub(in crate::integration_tests::test_config::vitest) options: Options,
    pub(in crate::integration_tests::test_config::vitest) projects: Vec<Options>,
    pub(in crate::integration_tests::test_config::vitest) explicit_projects: bool,
    pub(in crate::integration_tests::test_config::vitest) read: bool,
    /// Source offset of the first part whose projects are not proven.
    pub(in crate::integration_tests::test_config::vitest) gap: Option<u32>,
}

pub(in crate::integration_tests::test_config::vitest) fn root_config(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    mapped: Option<&Path>,
    resolver: &dyn ImportResolution,
) -> Result<Option<RootConfig>> {
    with_program_ctx(program, source, path, resolver, |ctx| {
        ctx.project_base = mapped.map(Into::into);
        let config = config_module::exported_config(program, ctx)?;
        Ok(config.map(|mut config| {
            if config.partial && config.projects.explicit {
                // The unread part can add projects to the ones that were read.
                config.projects.options.push(unresolved_entry());
            }
            let (projects, _, explicit_projects) = finish_project_list(config.projects);
            RootConfig {
                options: config.options,
                projects,
                explicit_projects,
                read: config.read,
                gap: config.gap,
            }
        }))
    })
}
