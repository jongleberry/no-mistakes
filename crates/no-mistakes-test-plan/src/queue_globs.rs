//! Plan warnings for queue globs that select no file.

use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::queue::globs::unmatched_globs;
use no_mistakes_core::tests::Warning;
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub const WARNING_TYPE: &str = "empty-queue-glob";

/// What a glob without a file means for a plan. Its TypeScript queue edges do not
/// follow the globs, but the other ones exist only where a glob matches.
const EFFECT: &str = "Queue edges of Kafka topics and of languages other than TypeScript and JavaScript, and the tests behind them, can be missing until the glob is corrected.";

pub fn warnings(
    root: &Path,
    config: &NoMistakesConfig,
    sources: &SourceStore,
    visible: &[PathBuf],
) -> Vec<Warning> {
    unmatched_globs(root, config, sources, visible)
        .into_iter()
        .map(|glob| Warning {
            r#type: WARNING_TYPE.into(),
            file: relative_slash_path(root, &glob.file),
            line: u32::try_from(glob.line).ok(),
            message: format!("{}. {EFFECT}", glob.message),
        })
        .collect()
}
