//! `.js`, `.mjs` and `.cjs` files with JSX. The shared facts hold no queue code
//! for them, so the shared reader reads them again.
use super::UnreadFile;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::facts::{
    collect_file_facts_from_program, TsFactContext, TsFactPlan,
};
use crate::config::v2::NoMistakesConfig;
use crate::queue::extract::FileFacts;
use oxc_ast::ast::Program;
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Add the queue facts of each file that parses with JSX to `facts`, and return
/// the files that are still unread.
pub(in crate::queue) fn read_again(
    root: &Path,
    config: &NoMistakesConfig,
    session: &AnalysisSession,
    unread: Vec<UnreadFile>,
    facts: &mut HashMap<PathBuf, FileFacts>,
) -> Vec<UnreadFile> {
    let context = TsFactContext {
        root: root.to_path_buf(),
        queue_project_factory_names: config.queues.factories.queue_names(),
        queue_factory_roles: config.queue_factory_roles(),
        ..TsFactContext::default()
    };
    // The queue facts depend on the factories, and so on the report's configuration.
    let settings = format!("{:?}", context.queue_factory_roles);
    let plan = TsFactPlan {
        queue_project: true,
        ..TsFactPlan::default()
    };
    let read = unread
        .into_par_iter()
        .map(|file| {
            let collect = |program: &Program<'_>, text: &str| {
                collect_file_facts_from_program(
                    &file.path, plan, &context, text, program, None, None,
                )
                .queue_project
                .unwrap_or_default()
            };
            let read =
                session.reread_program_with(root, &file.path, &file.failure, &settings, collect);
            (file, read)
        })
        .collect::<Vec<_>>();
    let mut still_unread = Vec::new();
    for (file, read) in read {
        match read {
            Ok(queue) => {
                facts.insert(file.path, queue);
            }
            Err(failure) => still_unread.push(UnreadFile { failure, ..file }),
        }
    }
    still_unread
}
