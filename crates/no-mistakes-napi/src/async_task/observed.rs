use super::{to_invocation_napi_error, to_napi_error};
use anyhow::Context;
use napi::bindgen_prelude::Buffer;
use no_mistakes::diagnostics::{DiagnosticRequestGuard, TimingKind};
use serde_json::Value;

pub(super) const DIAGNOSTICS_JSON_MARKER: &str = "\nno-mistakes-diagnostics-json: ";

pub(crate) fn execute_json(
    input: &Buffer,
    run: impl FnOnce(Value) -> napi::Result<String> + Send,
    text: bool,
) -> napi::Result<Buffer> {
    execute_json_with_spawner(
        input.as_ref(),
        run,
        text,
        no_mistakes::invocation::stack::spawn_analysis_thread,
    )
    .map(Buffer::from)
}

pub(crate) fn execute_json_with_spawner(
    input: &[u8],
    run: impl FnOnce(Value) -> napi::Result<String> + Send,
    text: bool,
    spawn: impl FnOnce(
        usize,
        Box<dyn FnOnce() -> napi::Result<Vec<u8>> + Send + '_>,
    ) -> std::io::Result<napi::Result<Vec<u8>>>,
) -> napi::Result<Vec<u8>> {
    no_mistakes::invocation::stack::run_with_analysis_stack_with(
        || {
            let (mut options, invocation_options) =
                no_mistakes::invocation::extract_napi_options_value(super::utf8_json_bytes(input)?)
                    .map_err(to_napi_error)?;
            let request = DiagnosticRequestGuard::extract(&mut options).map_err(to_napi_error)?;
            let mut invocation_guard = None;
            let output = (|| {
                ensure_roots(&options).map_err(to_napi_error)?;
                let prepare =
                    || no_mistakes::invocation::InvocationGuard::acquire(invocation_options);
                invocation_guard = Some(
                    match &request {
                        Some(request) => request.observer.trace(
                            "invocation.prepare",
                            TimingKind::Serial,
                            prepare,
                        ),
                        None => prepare(),
                    }
                    .map_err(to_invocation_napi_error)?,
                );
                let warning =
                    no_mistakes::cli::init_rayon_threads_if_requested(invocation_options.jobs)
                        .map_err(to_napi_error)?;
                no_mistakes::invocation::check_timeout().map_err(to_invocation_napi_error)?;
                let run = || no_mistakes::ast::with_request_parse_cache(|| run(options));
                let output = match &request {
                    Some(request) => {
                        request
                            .observer
                            .trace("invocation.dispatch", TimingKind::Serial, run)
                    }
                    None => run(),
                };
                no_mistakes::invocation::check_timeout().map_err(to_invocation_napi_error)?;
                if text {
                    output
                } else {
                    output.map(|json| no_mistakes::cli::attach_jobs_pool_warning(json, warning))
                }
            })();
            let output = finish_bytes(output, request.as_ref(), text);
            drop(invocation_guard);
            output
        },
        spawn,
    )
    .map_err(|error| {
        napi::Error::from_reason(format!("failed to start analysis worker thread: {error}"))
    })?
}

/// Check the `root` of a call, and of each report in an `analyzeProject()` call.
fn ensure_roots(options: &Value) -> anyhow::Result<()> {
    let reports = options.get("reports").and_then(Value::as_array);
    std::iter::once(options)
        .chain(reports.into_iter().flatten())
        .filter_map(|request| request.get("root")?.as_str())
        .try_for_each(|root| {
            no_mistakes::cli::ensure_root_directory(root.as_ref()).context("invalid root")
        })
}

pub(crate) fn execute_pure_bytes(
    input: Value,
    run: impl FnOnce(Value) -> napi::Result<String> + Send,
) -> napi::Result<Vec<u8>> {
    no_mistakes::invocation::stack::run_with_analysis_stack(|| {
        let mut input = input;
        let request = DiagnosticRequestGuard::extract(&mut input).map_err(to_napi_error)?;
        let output = match &request {
            Some(request) => request
                .observer
                .trace("analysis", TimingKind::Serial, || run(input)),
            None => run(input),
        };
        finish_bytes(output, request.as_ref(), false)
    })
    .map_err(|error| {
        napi::Error::from_reason(format!("failed to start analysis worker thread: {error}"))
    })?
}

fn finish_bytes(
    output: napi::Result<String>,
    request: Option<&DiagnosticRequestGuard>,
    text: bool,
) -> napi::Result<Vec<u8>> {
    let Some(diagnostics) = request.and_then(|request| request.report(output.is_ok())) else {
        return output.map(String::into_bytes);
    };
    let diagnostics = serde_json::json!(diagnostics).to_string();
    match output {
        // Native JSON stays opaque so source ASTs retain their full nesting depth.
        Ok(result) => {
            let result = if text {
                serde_json::Value::String(result).to_string()
            } else {
                result
            };
            Ok(format!("{{\"result\":{result},\"diagnostics\":{diagnostics}}}").into_bytes())
        }
        Err(mut error) => {
            error.reason.push_str(DIAGNOSTICS_JSON_MARKER);
            error.reason.push_str(&diagnostics);
            Err(error)
        }
    }
}

#[cfg(test)]
mod missing_paths_deleted_tests;
#[cfg(test)]
mod missing_paths_queues_server_tests;
#[cfg(test)]
mod missing_paths_tests;
#[cfg(test)]
mod tests;
