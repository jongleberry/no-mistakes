pub(crate) fn analyze_dynamodb_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let options = options::parse_options_value::<no_mistakes::dynamodb_api::DynamodbAnalyzeOptions>(
        options,
    )?;
    let report = no_mistakes::dynamodb_api::analyze(&options).map_err(options::to_napi_error)?;
    serde_json::to_string(&report).map_err(|error| options::to_napi_error(error.into()))
}

pub(crate) fn dynamodb_budgets_json_impl(options: serde_json::Value) -> napi::Result<String> {
    let options =
        options::parse_options_value::<no_mistakes::dynamodb_api::DynamodbBudgetsApiOptions>(
            options,
        )?;
    let report = no_mistakes::dynamodb_api::budgets(&options).map_err(options::to_napi_error)?;
    serde_json::to_string(&report).map_err(|error| options::to_napi_error(error.into()))
}

json_binding!(
    analyze_dynamodb_json,
    "analyzeDynamodbJson",
    analyze_dynamodb_json_impl
);

json_binding!(
    dynamodb_budgets_json,
    "dynamodbBudgetsJson",
    dynamodb_budgets_json_impl
);
