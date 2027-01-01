pub(crate) fn tests_why_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let options = parse_options_value::<TestsWhyOptions>(options)?;
    let args = build_why_args(options).map_err(to_napi_error)?;
    to_pretty_json(&no_mistakes::tests::why::why_steps(&args).map_err(to_napi_error)?)
}

const COMMENT_PLAN_CONTEXT: &str =
    "Failed to parse plan JSON. Make sure it is a valid output of `tests plan`.";
const GRAPH_PLAN_CONTEXT: &str = "Failed to parse plan JSON.";

pub(crate) fn tests_comment_markdown_impl(options: serde_json::Value) -> napi::Result<String> {
    let options = parse_options_value::<TestsPlanDocumentOptions>(options)?;
    let plan = load_plan_document(options, COMMENT_PLAN_CONTEXT).map_err(to_napi_error)?;
    Ok(no_mistakes::tests::comment::render_markdown_plan(&plan))
}

pub(crate) fn tests_graph_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let options = parse_options_value::<TestsPlanDocumentOptions>(options)?;
    let plan = load_plan_document(options, GRAPH_PLAN_CONTEXT).map_err(to_napi_error)?;
    to_pretty_json(&no_mistakes::tests::graph::graph_json(&plan).map_err(to_napi_error)?)
}

pub(crate) fn tests_graph_mermaid_impl(options: serde_json::Value) -> napi::Result<String> {
    let options = parse_options_value::<TestsPlanDocumentOptions>(options)?;
    let plan = load_plan_document(options, GRAPH_PLAN_CONTEXT).map_err(to_napi_error)?;
    no_mistakes::tests::graph::graph_mermaid(&plan).map_err(to_napi_error)
}

fn load_plan_document(
    options: TestsPlanDocumentOptions,
    parse_context: &'static str,
) -> AnyhowResult<no_mistakes::tests::TestPlan> {
    use no_mistakes::tests::TestPlan;
    match (options.plan_json, options.plan) {
        (Some(_), Some(_)) => bail!("pass only one of `plan` and `planJson`: each names the saved plan to read"),
        (Some(serde_json::Value::String(raw)), None) => TestPlan::from_saved_json(&raw),
        (Some(value), None) => TestPlan::from_saved_value(value),
        (None, Some(path)) => {
            let content = std::fs::read_to_string(&path)
                .with_context(|| format!("Failed to read plan from {path}"))?;
            TestPlan::from_saved_json(&content)
        }
        (None, None) => bail!("plan or planJson is required"),
    }
    .context(parse_context)
}


pub(crate) fn tests_audit_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let options = parse_options_value::<TestsAuditOptions>(options)?;
    let plan = load_audit_artifact(options.plan_json, options.plan, "plan").map_err(to_napi_error)?;
    let observations = load_audit_artifact(options.observations_json, options.observations, "observations").map_err(to_napi_error)?;
    let report = no_mistakes::audit_test_selection(&plan, &observations).map_err(to_napi_error)?;
    to_pretty_json(&report)
}

fn load_audit_artifact<T: serde::de::DeserializeOwned>(json: Option<serde_json::Value>, path: Option<String>, field: &str) -> AnyhowResult<T> {
    let (value, artifact, file) = match (json, path) {
        (Some(value), None) => {
            let value = match value {
                serde_json::Value::String(raw) => serde_json::from_str(&raw)
                    .with_context(|| format!("Invalid {field}Json JSON text; regenerate a schema_version 1 artifact"))?,
                value => value,
            };
            (value, format!("{field}Json"), None)
        }
        (None, Some(path)) => {
            let content = std::fs::read_to_string(&path)
                .with_context(|| format!("Failed to read audit artifact {path}"))?;
            let message = format!("Invalid audit artifact {path}");
            let value = serde_json::from_str(&content).with_context(|| message.clone())?;
            (value, format!("{field} file"), Some((content, message)))
        }
        _ => bail!("Exactly one of {field} and {field}Json is required"),
    };
    let mut renamed = false;
    let value = decamelize_audit_artifact(value, &mut renamed)
        .with_context(|| format!("Invalid {artifact} fields; regenerate a schema_version 1 artifact"))?;
    if let Some((content, message)) = file {
        // Replay only native errors. The original keys can mask a bad value after normalization.
        return serde_json::from_value(value).map_err(|error| {
            if renamed {
                error
            } else {
                serde_json::from_str::<T>(&content).err().unwrap_or(error)
            }
        }).context(message);
    }
    serde_json::from_value(value)
        .with_context(|| format!("Invalid {artifact} artifact shape; regenerate a schema_version 1 artifact"))
}

include!("cli_parity_audit_artifacts.rs");
