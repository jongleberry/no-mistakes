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

/// Shared-struct functions whose unread options are rejected by name.
#[derive(Clone, Copy)]
pub(crate) enum SharedOptionsFunction {
    Queues,
    QueueCheck,
    QueueEdges,
    QueueRelated,
    ServerRoutes,
    ServerRouteList,
    ServerRouteEdges,
    ServerRouteRelated,
    ServerContracts,
    ReactAnalyze,
    ReactCheck,
    ReactUsages,
    ResolveConfig,
    Check,
    WriteCheckBaseline,
    CheckReport,
    PlaywrightCheck,
    PlaywrightEdges,
    PlaywrightRelated,
    PlaywrightTests,
    InfraResourceRefs,
    InfraOutputs,
    InfraTestFor,
    Symbols,
}

/// Rejects the first option that `function` does not read.
pub(crate) fn reject_unread(function: SharedOptionsFunction, options: &Value) -> napi::Result<()> {
    let Some(options) = options.as_object() else {
        return Ok(());
    };
    match unread(function, options) {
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
    let Some(function) = report_function(report_type) else {
        return Ok(());
    };
    match unread(function, options) {
        Some(message) => anyhow::bail!("{message}"),
        None => Ok(()),
    }
}

fn unread(function: SharedOptionsFunction, options: &Map<String, Value>) -> Option<String> {
    let impact = options.get("mode").and_then(Value::as_str) == Some("signature-impact");
    let (shown, fields) = function_spec(function, impact);
    let read = fields.split_whitespace().collect::<Vec<_>>();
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

/// `None` for a report type whose struct has only fields that it reads.
fn report_function(report_type: &str) -> Option<SharedOptionsFunction> {
    use SharedOptionsFunction as F;
    Some(match report_type {
        "queues" => F::Queues,
        "queueCheck" => F::QueueCheck,
        "queueEdges" => F::QueueEdges,
        "queueRelated" => F::QueueRelated,
        "serverRoutes" => F::ServerRoutes,
        "serverRouteList" => F::ServerRouteList,
        "serverRouteEdges" => F::ServerRouteEdges,
        "serverRouteRelated" => F::ServerRouteRelated,
        "serverContracts" => F::ServerContracts,
        "reactAnalyze" => F::ReactAnalyze,
        "reactCheck" => F::ReactCheck,
        "reactUsages" => F::ReactUsages,
        "resolveConfig" => F::ResolveConfig,
        // `timings` and `allowGrowth` belong to a whole `check` run, not to one report.
        "check" => F::CheckReport,
        "playwrightCheck" => F::PlaywrightCheck,
        "playwrightEdges" => F::PlaywrightEdges,
        "playwrightRelated" => F::PlaywrightRelated,
        "playwrightTests" => F::PlaywrightTests,
        "infraResourceRefs" => F::InfraResourceRefs,
        "infraOutputs" => F::InfraOutputs,
        "infraTestFor" => F::InfraTestFor,
        "symbols" => F::Symbols,
        _ => return None,
    })
}

fn function_spec(function: SharedOptionsFunction, impact: bool) -> (&'static str, &'static str) {
    use SharedOptionsFunction as F;
    const QUEUES: &str = "config filters root tsconfig";
    const LIST: &str = "config files filters root roots tsconfig";
    const EDGES: &str = "config depth files filters root roots tsconfig";
    const RELATED: &str = "config direction files filters root roots tsconfig";
    // `allowGrowth` without `writeCheckBaseline` has its own message.
    const CHECK: &str =
        "allowGrowth transfer base catalogConflictTreatment catalogConflicts config \
                         connectionEnv effort includeRunnerConfigDeadlines includeSqlVerdicts \
                         includeSuppressed only root skip timings tsconfig";
    const PW_RELATED: &str = "allowSkippedTests app assertConditionalTests config files \
                              playwrightConfig project root";
    match function {
        F::Queues => ("`queues`", QUEUES),
        F::ServerRoutes => ("`serverRoutes`", QUEUES),
        F::QueueCheck => (
            "`queueCheck`",
            "config filters includeDiagnostics root tsconfig",
        ),
        F::ServerRouteList => (
            "`serverRouteList`",
            "config files filters includeDiagnostics root roots tsconfig",
        ),
        F::ServerContracts => ("`serverContracts`", LIST),
        F::QueueEdges => ("`queueEdges`", EDGES),
        F::ServerRouteEdges => (
            "`serverRouteEdges`",
            "config depth files filters includeDiagnostics root roots tsconfig",
        ),
        F::QueueRelated => ("`queueRelated`", RELATED),
        F::ServerRouteRelated => (
            "`serverRouteRelated`",
            "config direction files filters includeDiagnostics root roots tsconfig",
        ),
        F::ReactAnalyze => (
            "`reactAnalyze`",
            "config files includeDiagnostics root targets tsconfig",
        ),
        F::ReactCheck => (
            "`reactCheck`",
            "assertNoFetch config files includeDiagnostics root targets tsconfig",
        ),
        F::ReactUsages => (
            "`reactUsages`",
            "config files include root target targets tsconfig",
        ),
        F::ResolveConfig => ("`resolveConfig`", "config root tsconfig view"),
        F::Check => ("`check`", "allowGrowth base catalogConflictTreatment catalogConflicts config connectionEnv effort files includeRunnerConfigDeadlines includeSqlVerdicts includeSuppressed only root skip timings tsconfig"),
        F::WriteCheckBaseline => ("`writeCheckBaseline`", CHECK),
        F::CheckReport => (
            "`check`",
            "base catalogConflictTreatment catalogConflicts config connectionEnv effort \
             includeRunnerConfigDeadlines includeSqlVerdicts includeSuppressed only root skip \
             tsconfig",
        ),
        F::PlaywrightCheck => (
            "`playwrightCheck`",
            "allowSkippedTests app assertConditionalTests assertUniqueHtmlIds \
             assertUniqueTestIds config playwrightConfig project root",
        ),
        F::PlaywrightEdges => (
            "`playwrightEdges`",
            "allowSkippedTests app assertConditionalTests config playwrightConfig project root",
        ),
        F::PlaywrightRelated => ("`playwrightRelated`", PW_RELATED),
        F::PlaywrightTests => ("`playwrightTests`", PW_RELATED),
        F::InfraResourceRefs => ("`infraResourceRefs`", "address config includeSkipped root"),
        F::InfraOutputs => ("`infraOutputs`", "config moduleDir root"),
        F::InfraTestFor => ("`infraTestFor`", "config includeSkipped root tfFile"),
        F::Symbols if impact => (
            "`symbols` in signature-impact mode",
            "config files mode root symbol tsconfig",
        ),
        F::Symbols => (
            "`symbols` in list mode",
            "config files include kinds mode root tsconfig",
        ),
    }
}

#[cfg(test)]
mod tests;
