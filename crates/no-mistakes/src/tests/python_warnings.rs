//! What the Python analysis of a prepared request could not prove.

use super::plan::relative_path;
use super::prepared_plan::PreparedTestPlanRequest;
use super::{TestFramework, Warning};
use std::path::Path;

impl PreparedTestPlanRequest {
    /// First-party imports without an edge, once the graph is built.
    ///
    /// A prepared request keeps them off stderr, so a report that can build
    /// the graph returns them, or prints them itself when it has no field for
    /// them, as `tests why` does. That includes other frameworks' plans: an edge
    /// between two languages can run through such an import.
    pub fn append_python_import_warnings(&self, warnings: &mut Vec<Warning>) {
        warnings.extend(self.route_warnings());
        let gaps = self.source_store().python_import_gaps().iter();
        warnings.extend(gaps.map(|(path, message)| {
            self.warning("python-import-unresolved", path, message.clone())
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
        let duplicates: std::collections::BTreeMap<_, _> = self
            .source_store()
            .python_fixture_errors()
            .into_iter()
            .map(|(path, error)| {
                (
                    relative_path(&self.root, &path),
                    crate::codebase::lang_frontends::pytest::parse_gap_message(&error),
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
    pub fn python_warnings(&self, framework: Option<TestFramework>) -> Vec<Warning> {
        let sources = self.source_store();
        let errors = match framework {
            Some(TestFramework::Python) => sources.python_fixture_errors(),
            None => {
                use no_mistakes::codebase::lang_frontends::source_text::SourceLanguage;
                let unread =
                    sources.unread_sources(|_, language| language == SourceLanguage::Python);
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
            self.warning("python-fixture-unanalyzable", path, message)
        });
        let imports = sources
            .python_import_gaps()
            .iter()
            .filter(|(path, message)| {
                !errors.get(path).is_some_and(|error| {
                    *message == crate::codebase::lang_frontends::pytest::parse_gap_message(error)
                })
            })
            .map(|(path, message)| self.warning("python-import-unresolved", path, message.clone()));
        fixtures
            .chain(imports)
            .chain(self.route_warnings())
            .collect()
    }

    fn route_warnings(&self) -> Vec<Warning> {
        self.source_store()
            .django_route_gaps()
            .iter()
            .map(|(file, line, message)| {
                let kind =
                    no_mistakes::codebase::ts_source::SourceStore::python_route_gap_kind(message);
                let mut warning = self.warning(kind, file, message.clone());
                warning.line = Some(*line as u32);
                warning
            })
            .chain(
                self.source_store()
                    .python_client_gaps()
                    .map(|(file, line, message)| {
                        let mut warning =
                            self.warning("python-http-unresolved", file, message.into());
                        warning.line = Some(line as u32);
                        warning
                    }),
            )
            .collect()
    }

    fn warning(&self, kind: &str, path: &Path, message: String) -> Warning {
        Warning {
            r#type: kind.to_owned(),
            file: relative_path(&self.root, path),
            message,
            line: None,
        }
    }
}
