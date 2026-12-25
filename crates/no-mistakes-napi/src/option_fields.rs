//! Which options each function reads, where several functions share one struct.
//!
//! `deny_unknown_fields` accepts every field that any user of the struct reads.
//! A function that skips one of them answers a different question than the
//! caller asked, so such a field is rejected by name.
//!
//! `root`, `tsconfig` and `config` name the project. Callers pass one object with
//! all three to several functions, so these stay accepted without an effect too:
//! `tsconfig` in `resolveConfig`, `config` in `symbolsList`.

use serde_json::{Map, Value};

/// Rejects the first option that `function` does not read.
pub(crate) fn reject_unread(function: &str, options: &Value) -> napi::Result<()> {
    let Some(options) = options.as_object() else {
        return Ok(());
    };
    match unread(function, function, options) {
        Some(message) => Err(napi::Error::from_reason(format!(
            "invalid options JSON: {message}"
        ))),
        None => Ok(()),
    }
}

/// The same for the report's own fields. Call it before the shared options of
/// the batch are merged in: those may sit beside a report that has no use for them.
pub(crate) fn reject_unread_in_report(
    report_type: &str,
    options: &Map<String, Value>,
) -> anyhow::Result<()> {
    // `timings` and `allowGrowth` belong to a whole `check` run, not to one report.
    let reader = match report_type {
        "check" => "checkReport",
        other => other,
    };
    match unread(reader, report_type, options) {
        Some(message) => anyhow::bail!("{message}"),
        None => Ok(()),
    }
}

fn unread(reader: &str, shown: &str, options: &Map<String, Value>) -> Option<String> {
    let impact = options.get("mode").and_then(Value::as_str) == Some("signature-impact");
    let (reader, shown) = match (reader, impact) {
        ("symbols", true) => ("symbolsImpact", "`symbols` in signature-impact mode".into()),
        ("symbols", false) => ("symbolsList", "`symbols` in list mode".into()),
        _ => (reader, format!("`{shown}`")),
    };
    let read = read_fields(reader)?.split_whitespace().collect::<Vec<_>>();
    let field = options
        .keys()
        .find(|field| !read.contains(&field.as_str()))?;
    let expected = read
        .iter()
        .map(|field| format!("`{field}`"))
        .collect::<Vec<_>>()
        .join(", ");
    Some(format!(
        "unknown field `{field}` for {shown}, expected one of {expected}"
    ))
}

/// `None` for a function whose struct has only fields that it reads.
fn read_fields(function: &str) -> Option<&'static str> {
    Some(match function {
        "queues" | "serverRoutes" => "config filters root tsconfig",
        "queueCheck" => "config filters includeDiagnostics root tsconfig",
        "serverRouteList" | "serverContracts" => "config files filters root roots tsconfig",
        "queueEdges" | "serverRouteEdges" => "config depth files filters root roots tsconfig",
        "queueRelated" | "serverRouteRelated" => {
            "config direction files filters root roots tsconfig"
        }
        "reactAnalyze" => "config files includeDiagnostics root targets tsconfig",
        "reactCheck" => "assertNoFetch config files includeDiagnostics root targets tsconfig",
        "reactUsages" => "config files include root target targets tsconfig",
        "resolveConfig" => "config root tsconfig view",
        // `allowGrowth` without `writeCheckBaseline` has its own message.
        "check" | "writeCheckBaseline" => {
            "allowGrowth base catalogConflictTreatment catalogConflicts config connectionEnv \
             effort includeRunnerConfigDeadlines includeSqlVerdicts includeSuppressed only root \
             skip timings tsconfig"
        }
        "checkReport" => {
            "base catalogConflictTreatment catalogConflicts config connectionEnv effort \
             includeRunnerConfigDeadlines includeSqlVerdicts includeSuppressed only root skip \
             tsconfig"
        }
        "playwrightCheck" => {
            "allowSkippedTests app assertConditionalTests assertUniqueHtmlIds \
             assertUniqueTestIds config playwrightConfig project root"
        }
        "playwrightEdges" => {
            "allowSkippedTests app assertConditionalTests config playwrightConfig project root"
        }
        "playwrightRelated" | "playwrightTests" => {
            "allowSkippedTests app assertConditionalTests config files playwrightConfig project \
             root"
        }
        "infraResourceRefs" => "address config root",
        "infraOutputs" => "config moduleDir root",
        "infraTestFor" => "config root tfFile",
        "symbolsList" => "config files include kinds mode root tsconfig",
        "symbolsImpact" => "config files mode root symbol tsconfig",
        _ => return None,
    })
}

#[cfg(test)]
mod tests;
