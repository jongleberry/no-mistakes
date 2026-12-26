/// What the Swift facts behind this report's edges could not read. An unread
/// manifest or Xcode project can hide links, so the graph carries these
/// warnings. A report whose relationships use no Swift facts gets none.
fn swift_gaps(
    use_symbols: bool,
    shared: &SharedTraversalContext,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
) -> Result<Vec<crate::codebase::ts_resolver::TsConfigDiagnostic>> {
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind as Kind};
    let swift = &shared.config.tests.swift;
    let is_configured = !swift.packages.is_empty() || !swift.xcode.is_empty();
    if !is_configured || !graph::GraphBuildPlan::from_allowed(allowed).needs_swift_facts() {
        return Ok(Vec::new());
    }
    let graph = report_graph(use_symbols, shared, allowed)?;
    let gaps = graph.swift_warnings.iter().map(|warning| TsConfigDiagnostic {
        kind: match warning.r#type.as_str() {
            "swift-xcode-incomplete" => Kind::SwiftXcodeIncomplete,
            _ => Kind::SwiftManifestIncomplete,
        },
        config: None,
        file: Some(PathBuf::from(&warning.file)),
        line: warning.line,
        detail: warning.message.clone(),
        candidates: Vec::new(),
    });
    Ok(gaps.collect())
}
