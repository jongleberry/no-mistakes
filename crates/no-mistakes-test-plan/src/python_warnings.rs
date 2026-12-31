//! What the Python analysis of a prepared request could not prove.

use no_mistakes_core::tests::plan::relative_path;
use no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::tests::{TestFramework, Warning};
use std::path::Path;

/// First-party imports without an edge, once the graph is built.
///
/// A prepared request keeps them off stderr, so a report that can build
/// the graph returns them, or prints them itself when it has no field for
/// them, as `tests why` does. That includes other frameworks' plans: an edge
/// between two languages can run through such an import.
pub fn append_python_import_warnings(
    request: &PreparedTestPlanRequest,
    warnings: &mut Vec<Warning>,
) {
    warnings.extend(framework_warnings(request));
    let gaps = request.source_store().python_import_gaps().iter();
    warnings.extend(gaps.map(|(path, message)| {
        warning(request, "python-import-unresolved", path, message.clone())
    }));
    // Another framework's plan can also have emitted the graph's parse gap.
    let fixtures: std::collections::BTreeSet<_> = warnings
        .iter()
        .filter(|warning| warning.r#type == "python-fixture-unanalyzable")
        .map(|warning| warning.file.clone())
        .collect();
    if fixtures.is_empty() {
        return;
    }
    let duplicates: std::collections::BTreeMap<_, _> = request
        .source_store()
        .python_fixture_errors()
        .into_iter()
        .map(|(path, error)| {
            (
                relative_path(&request.root, &path),
                no_mistakes_core::codebase::lang_frontends::pytest::parse_gap_message(&error),
            )
        })
        .collect();
    warnings.retain(|warning| {
        warning.r#type != "python-import-unresolved"
            || !fixtures.contains(&warning.file)
            || duplicates.get(&warning.file) != Some(&warning.message)
    });
}

/// The warnings of a plan for `framework`, or for no framework.
pub fn python_warnings(
    request: &PreparedTestPlanRequest,
    framework: Option<TestFramework>,
) -> Vec<Warning> {
    let sources = request.source_store();
    let errors = match framework {
        Some(TestFramework::Python) => sources.python_fixture_errors(),
        None => {
            use no_mistakes_core::codebase::lang_frontends::source_text::SourceLanguage;
            let unread = sources.unread_sources(|_, language| language == SourceLanguage::Python);
            sources
                .python_fixture_errors()
                .into_iter()
                .filter(|(path, _)| !unread.contains_key(path))
                .collect()
        }
        Some(_) => Default::default(),
    };
    let fixtures = errors.iter().map(|(path, error)| {
        let message = format!("Could not analyze pytest fixtures: {error}");
        warning(request, "python-fixture-unanalyzable", path, message)
    });
    let imports = sources
        .python_import_gaps()
        .iter()
        .filter(|(path, message)| {
            !errors.get(path).is_some_and(|error| {
                *message
                    == no_mistakes_core::codebase::lang_frontends::pytest::parse_gap_message(error)
            })
        })
        .map(|(path, message)| warning(request, "python-import-unresolved", path, message.clone()));
    fixtures
        .chain(imports)
        // FastAPI warnings are scoped to reached files by graph_warnings.
        .chain(
            framework_warnings(request)
                .into_iter()
                .filter(|w| w.r#type != "fastapi-route-unresolved"),
        )
        .collect()
}

fn framework_warnings(request: &PreparedTestPlanRequest) -> Vec<Warning> {
    request
        .source_store()
        .django_route_gaps()
        .iter()
        .map(|(file, line, message)| {
            let kind =
                no_mistakes_core::codebase::ts_source::SourceStore::python_route_gap_kind(message);
            let mut warning = warning(request, kind, file, message.clone());
            warning.line = Some(*line as u32);
            warning
        })
        .chain(request.source_store().unread_apps().map(|file| {
            warning(
                request,
                "django-settings-unresolved",
                file,
                no_mistakes_core::codebase::ts_source::SourceStore::UNREAD_APPS_MESSAGE.into(),
            )
        }))
        .chain(
            request
                .source_store()
                .python_client_gaps()
                .map(|(file, line, message)| {
                    let mut warning =
                        warning(request, "python-http-unresolved", file, message.into());
                    warning.line = Some(line as u32);
                    warning
                }),
        )
        .collect()
}

fn warning(request: &PreparedTestPlanRequest, kind: &str, path: &Path, message: String) -> Warning {
    Warning {
        r#type: kind.to_owned(),
        file: relative_path(&request.root, path),
        message,
        line: None,
    }
}
