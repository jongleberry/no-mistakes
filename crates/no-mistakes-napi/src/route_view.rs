use crate::options::ProjectOptions;
use no_mistakes::server_routes::{Diagnostic, ProjectReport};
use serde::Serialize;

/// Keep array serialization unchanged unless the caller requests diagnostics.
/// Standalone and batched calls borrow diagnostics from the same analysis as the rows.
#[derive(Serialize)]
#[serde(untagged)]
pub(crate) enum RouteView<'a, T> {
    Rows(T),
    Routes {
        routes: T,
        diagnostics: &'a [Diagnostic],
    },
    Edges {
        edges: T,
        diagnostics: &'a [Diagnostic],
    },
}

impl<'a, T> RouteView<'a, T> {
    pub(crate) fn routes(options: &ProjectOptions, report: &'a ProjectReport, routes: T) -> Self {
        if options.include_diagnostics {
            Self::Routes {
                routes,
                diagnostics: &report.diagnostics,
            }
        } else {
            Self::Rows(routes)
        }
    }

    pub(crate) fn edges(options: &ProjectOptions, report: &'a ProjectReport, edges: T) -> Self {
        if options.include_diagnostics {
            Self::Edges {
                edges,
                diagnostics: &report.diagnostics,
            }
        } else {
            Self::Rows(edges)
        }
    }
}
