#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum JsonOutputFormat {
    #[default]
    Json,
    CompactJson,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct FlowOptions {
    pub(crate) target: Option<String>,
    pub(crate) root: Option<String>,
    pub(crate) tsconfig: Option<String>,
    pub(crate) config: Option<String>,
    pub(crate) direction: Option<String>,
    pub(crate) depth: Option<usize>,
    pub(crate) relationships: Vec<String>,
    pub(crate) format: JsonOutputFormat,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct TestsTargetsOptions {
    pub(crate) framework: Option<String>,
    pub(crate) root: Option<String>,
    pub(crate) config: Option<String>,
    pub(crate) files: Vec<String>,
    pub(crate) format: JsonOutputFormat,
}

fn json_value_presence<'de, D>(deserializer: D) -> Result<Option<Value>, D::Error>
where
    D: Deserializer<'de>,
{
    Value::deserialize(deserializer).map(Some)
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct TestsPlanOptions {
    pub(crate) full_warning_files: bool,
    pub(crate) framework: Option<String>,
    pub(crate) root: Option<String>,
    pub(crate) config: Option<String>,
    pub(crate) tsconfig: Option<String>,
    pub(crate) base: Option<String>,
    pub(crate) head: Option<String>,
    pub(crate) from_git_diff: Option<String>,
    pub(crate) changed_files: Vec<String>,
    pub(crate) changed_files_file: Option<String>,
    pub(crate) changes: Option<String>,
    pub(crate) diff: Option<String>,
    pub(crate) diff_file: Option<String>,
    pub(crate) diff_stdin: bool,
    pub(crate) diff_command: Option<String>,
    pub(crate) entrypoints: Vec<EntrypointOption>,
    pub(crate) include_symbols: bool,
    pub(crate) environment: Option<String>,
    #[serde(deserialize_with = "json_value_presence")]
    pub(crate) report_size_limit: Option<Value>,
    pub(crate) full_suite_threshold: Option<ThresholdInput>,
    pub(crate) limit_percent: Option<f64>,
    pub(crate) limit_files: Option<usize>,
    pub(crate) global_config_fallback: Option<bool>,
    pub(crate) unresolved_config: Option<no_mistakes::config::v2::schema::UnresolvedTestConfig>,
    pub(crate) direct_test_owner: bool,
    pub(crate) include_comment: bool,
    pub(crate) include_glob: Vec<String>,
    pub(crate) configuration: Option<String>,
    pub(crate) format: JsonOutputFormat,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct TestsImpactOptions {
    pub(crate) root: Option<String>,
    pub(crate) config: Option<String>,
    pub(crate) tsconfig: Option<String>,
    pub(crate) entrypoints: Vec<EntrypointOption>,
    pub(crate) include_symbols: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct TestsWhyOptions {
    pub(crate) framework: Option<String>,
    pub(crate) root: Option<String>,
    pub(crate) config: Option<String>,
    pub(crate) tsconfig: Option<String>,
    pub(crate) test: Option<String>,
    pub(crate) changed: Option<String>,
    pub(crate) plan: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct TestsPlanDocumentOptions {
    pub(crate) plan: Option<String>,
    pub(crate) plan_json: Option<Value>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct TestsAuditOptions {
    pub(crate) plan: Option<String>,
    pub(crate) plan_json: Option<Value>,
    pub(crate) observations: Option<String>,
    pub(crate) observations_json: Option<Value>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum ThresholdInput {
    Count(usize),
    Text(String),
}

impl ThresholdInput {
    pub(crate) fn parse(self) -> Result<no_mistakes::tests::plan::FullSuiteThreshold, String> {
        match self {
            Self::Count(n) => Ok(no_mistakes::tests::plan::FullSuiteThreshold::Count(n)),
            Self::Text(value) => value.parse(),
        }
    }
}

impl TestsPlanOptions {
    pub(crate) fn report_limit(
        &self,
    ) -> napi::Result<no_mistakes::tests::plan::size::ReportSizeLimit> {
        use no_mistakes::tests::plan::size::ReportSizeLimit;
        match &self.report_size_limit {
            None => Ok(ReportSizeLimit::default()),
            Some(Value::String(value)) if value == "off" => Ok(ReportSizeLimit(usize::MAX)),
            Some(value) => value
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .map(ReportSizeLimit)
                .ok_or_else(|| {
                    napi::Error::from_reason(
                        "reportSizeLimit must be a finite unsigned integer or \"off\"",
                    )
                }),
        }
    }
}
