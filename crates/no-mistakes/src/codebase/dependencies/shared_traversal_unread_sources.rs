/// What the language frontends could not load, for the edges of this traversal.
fn frontend_diagnostics(
    shared: &SharedTraversalContext,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
) -> Vec<crate::codebase::ts_resolver::TsConfigDiagnostic> {
    unread_source_diagnostics(&shared.source_store(), allowed)
}

/// Files a language frontend could not read, when the traversal follows edges
/// of that language. For `GoImplements`, `native_gaps` filters parse errors to
/// `.go` files, so `.go` files are skipped here while `go.mod` is still reported.
/// Every skipped source is reported regardless of language or edge kind.
fn unread_source_diagnostics(
    sources: &crate::codebase::ts_source::SourceStore,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
) -> Vec<crate::codebase::ts_resolver::TsConfigDiagnostic> {
    use crate::codebase::lang_frontends::source_text::{SourceLanguage, SERVICE_ANALYSIS};

    let follows = |kinds: &[EdgeKind]| {
        allowed.is_none_or(|allowed| kinds.iter().any(|kind| allowed.contains(kind)))
    };
    // Route, HTTP, and queue kinds deliberately widen the warning to every
    // language frontend, even languages that may emit none of those edges.
    let shared = follows(&[
        EdgeKind::RouteRef,
        EdgeKind::HttpCall,
        EdgeKind::QueueEnqueue,
        EdgeKind::QueueWorker,
    ]);
    let mut unread = sources.unread_sources(|path, language| {
        let relationship = match language {
            SourceLanguage::Go
                if follows(&[EdgeKind::GoImplements])
                    && path.extension().is_some_and(|extension| extension == "go") =>
            {
                return false;
            }
            SourceLanguage::Go => RelationshipArg::Go,
            SourceLanguage::Queue => return shared,
            SourceLanguage::Python => RelationshipArg::Python,
            SourceLanguage::Rust => RelationshipArg::Rust,
            SourceLanguage::Ruby => RelationshipArg::Ruby,
            SourceLanguage::Php => RelationshipArg::Php,
            SourceLanguage::Java => RelationshipArg::Java,
            SourceLanguage::Kotlin => RelationshipArg::Kotlin,
            SourceLanguage::Elixir => RelationshipArg::Elixir,
            SourceLanguage::Csharp => RelationshipArg::Dotnet,
            SourceLanguage::Dart => RelationshipArg::Dart,
        };
        shared || language_relationship_edges(&relationship).is_some_and(follows)
    });
    unread.extend(sources.skipped_sources());
    unread
        .into_iter()
        .map(
            |(path, error)| crate::codebase::ts_resolver::TsConfigDiagnostic {
                kind: crate::codebase::ts_resolver::TsConfigDiagnosticKind::UnreadableSource,
                config: None,
                file: Some(path),
                line: None,
                detail: if error.starts_with(SERVICE_ANALYSIS) {
                    error
                } else {
                    format!("could not read this source: {error}")
                },
                candidates: Vec::new(),
            },
        )
        .collect()
}
