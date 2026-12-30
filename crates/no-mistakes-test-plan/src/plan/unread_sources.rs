#[path = "unread_sources_cross.rs"]
mod cross;

use no_mistakes_core::codebase::lang_frontends::source_text::{SourceLanguage, SERVICE_ANALYSIS};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::tests::plan::relative_path;
use no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::tests::{PlanArgs, TestFramework, TestPlan, Warning};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Unreadable-source warnings for a finished plan. Union and language plans
/// report unread files of their own language and queue sources; JS/TS, Swift,
/// and .NET plans report only unread backend/queue files that could affect the
/// plan's unselected tests. All plans also report every skipped source,
/// regardless of language or edge kind.
pub fn for_plan(
    args: &PlanArgs,
    prepared: &PreparedTestPlanRequest,
    plan: &TestPlan,
) -> Vec<Warning> {
    let mut warnings = match args.framework {
        None => language_warnings(
            &prepared.root,
            None,
            prepared.source_store(),
            &plan.warnings,
        ),
        Some(framework) => match planned_language(framework) {
            Some(language) => {
                let sources = prepared.source_store();
                let mut unread = sources
                    .unread_sources(|_, lang| lang == language || lang == SourceLanguage::Queue);
                if !args.direct_test_owner
                    && prepared.graph_is_initialized()
                    && plan.groups.last().is_some_and(|group| group.remaining > 0)
                {
                    let other = sources.unread_sources(|_, lang| {
                        lang != language && lang != SourceLanguage::Queue
                    });
                    if !other.is_empty() && cross::reaches_route(args, prepared) {
                        unread.extend(other);
                    }
                }
                to_warnings(&prepared.root, unread, &plan.warnings)
            }
            None => cross::warnings(args, prepared, plan, framework),
        },
    };
    if matches!(args.framework, None | Some(TestFramework::Rails)) {
        for (path, line) in prepared.source_store().ruby_mixin_gaps() {
            warnings.push(Warning {
                r#type: "ruby-mixin-unresolved".to_owned(),
                file: relative_path(&prepared.root, path),
                line: Some(*line),
                message: "A computed mixin can hide constant dependencies and leave tests out of the plan. Pass a module constant to include or prepend.".to_owned(),
            });
        }
    }
    for (path, reason) in prepared.source_store().skipped_sources() {
        let file = relative_path(&prepared.root, &path);
        if !warnings
            .iter()
            .chain(&plan.warnings)
            .any(|w| w.file == file && w.r#type == "unreadable-source")
        {
            warnings.push(Warning {
                r#type: "unreadable-source".to_owned(),
                file,
                line: None,
                message: format!("The plan can miss tests connected through this source: {reason}"),
            });
        }
    }
    warnings
}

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
        Some(framework) => match planned_language(framework) {
            Some(language) => Some(language),
            None => return Vec::new(),
        },
    };
    language_warnings(root, planned, sources, reported)
}

fn planned_language(framework: TestFramework) -> Option<SourceLanguage> {
    match framework {
        TestFramework::Python => Some(SourceLanguage::Python),
        TestFramework::Go => Some(SourceLanguage::Go),
        TestFramework::Cargo => Some(SourceLanguage::Rust),
        TestFramework::Rails => Some(SourceLanguage::Ruby),
        TestFramework::Php => Some(SourceLanguage::Php),
        TestFramework::Java => Some(SourceLanguage::Java),
        TestFramework::Kotlin => Some(SourceLanguage::Kotlin),
        TestFramework::Elixir => Some(SourceLanguage::Elixir),
        TestFramework::Dart => Some(SourceLanguage::Dart),
        TestFramework::Vitest
        | TestFramework::Playwright
        | TestFramework::Jest
        | TestFramework::Bun
        | TestFramework::Node
        | TestFramework::Swift
        | TestFramework::Dotnet => None,
    }
}

fn language_warnings(
    root: &Path,
    planned: Option<SourceLanguage>,
    sources: &SourceStore,
    reported: &[Warning],
) -> Vec<Warning> {
    let unread = sources.unread_sources(|_, language| {
        language == SourceLanguage::Queue || planned.is_none_or(|planned| planned == language)
    });
    to_warnings(root, unread, reported)
}

fn to_warnings(
    root: &Path,
    unread: BTreeMap<PathBuf, String>,
    reported: &[Warning],
) -> Vec<Warning> {
    unread
        .into_iter()
        .map(|(path, error)| Warning {
            r#type: "unreadable-source".to_owned(),
            file: relative_path(root, &path),
            line: None,
            message: if error.starts_with(SERVICE_ANALYSIS) {
                format!("{error}. Check the YAML definition, import paths and PSR-4 mappings. The plan may miss tests for unresolved services.")
            } else {
                format!("Could not read this source, so the plan can miss tests connected through it: {error}. Fix the file's encoding or permissions.")
            },
        })
        // The pytest warning already names an unread Python file and its error.
        .filter(|warning| {
            !reported.iter().any(|other| {
                other.r#type == "python-fixture-unanalyzable" && other.file == warning.file
            })
        })
        .collect()
}
