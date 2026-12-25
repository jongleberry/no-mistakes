use super::relative_path;
use crate::codebase::lang_frontends::source_text::SourceLanguage;
use crate::codebase::ts_source::SourceStore;
use crate::tests::{TestFramework, Warning};
use std::path::Path;

/// One warning for each file a frontend could not read, for the language of
/// the plan. A plan without a framework covers every language.
pub(crate) fn warnings(
    root: &Path,
    framework: Option<TestFramework>,
    sources: &SourceStore,
    reported: &[Warning],
) -> Vec<Warning> {
    let planned = match framework {
        None => None,
        Some(TestFramework::Python) => Some(SourceLanguage::Python),
        Some(TestFramework::Go) => Some(SourceLanguage::Go),
        Some(TestFramework::Cargo) => Some(SourceLanguage::Rust),
        Some(TestFramework::Rails) => Some(SourceLanguage::Ruby),
        Some(TestFramework::Php) => Some(SourceLanguage::Php),
        Some(TestFramework::Java) => Some(SourceLanguage::Java),
        Some(TestFramework::Kotlin) => Some(SourceLanguage::Kotlin),
        Some(TestFramework::Elixir) => Some(SourceLanguage::Elixir),
        Some(TestFramework::Dart) => Some(SourceLanguage::Dart),
        Some(_) => return Vec::new(),
    };
    sources
        .unread_sources(|_, language| {
            language == SourceLanguage::Queue || planned.is_none_or(|planned| planned == language)
        })
        .into_iter()
        .map(|(path, error)| Warning {
            r#type: "unreadable-source".to_owned(),
            file: relative_path(root, &path),
            line: None,
            message: format!(
                "Could not read this source, so the plan can miss tests connected through it: {error}. Fix the file's encoding or permissions."
            ),
        })
        // The pytest warning already names an unread Python file and its error.
        .filter(|warning| {
            !reported.iter().any(|other| {
                other.r#type == "python-fixture-unanalyzable" && other.file == warning.file
            })
        })
        .collect()
}
