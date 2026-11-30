#[cfg(not(coverage))]
use super::{AsyncTask, JsonValueTask};
#[cfg(all(not(test), not(coverage)))]
use napi_derive::napi;
use no_mistakes::codebase::rules::complexity::{analyze_complexity, ComplexityApiOptions};

pub(crate) fn complexity_json_impl(value: serde_json::Value) -> napi::Result<String> {
    let options = super::options::parse_options_value::<ComplexityApiOptions>(value)?;
    let report = analyze_complexity(&options).map_err(super::async_task::to_napi_error)?;
    serde_json::to_string(&report).map_err(super::async_task::to_napi_error)
}

json_binding!(complexity_json, "complexityJson", complexity_json_impl);

#[cfg(test)]
#[path = "complexity_tests.rs"]
mod tests;
