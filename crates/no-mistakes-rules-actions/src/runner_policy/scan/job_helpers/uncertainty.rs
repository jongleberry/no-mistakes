use super::super::super::options::{CompiledOptions, RequiredJobKey, WorkflowJob};

pub(in super::super) fn dynamic_matrix_detail(
    job: &serde_yaml::Mapping,
    reason: &str,
) -> Option<(String, String)> {
    let matrix = job.get("strategy")?.get("matrix")?;
    if let Some(raw) = matrix.as_str().and_then(single_line_expr) {
        return Some(("strategy.matrix".into(), raw.to_owned()));
    }
    let field = reason
        .strip_prefix("`strategy.matrix.")
        .and_then(|rest| rest.split_once('`'))
        .map(|(name, _)| name)?;
    let raw = matrix
        .as_mapping()?
        .get(serde_yaml::Value::String(field.to_owned()))?
        .as_str()
        .and_then(single_line_expr)?;
    Some((format!("strategy.matrix.{field}"), raw.to_owned()))
}

fn single_line_expr(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    (!trimmed.is_empty() && !trimmed.contains(['\n', '\r']) && trimmed.len() <= 160)
        .then_some(trimmed)
}

pub(in super::super) fn expected_assignment_policy(
    opts: &CompiledOptions,
    job: &WorkflowJob,
) -> &'static str {
    let required = opts
        .required_jobs
        .contains_key(&RequiredJobKey::WorkflowJob(job.clone()))
        || opts
            .required_jobs
            .contains_key(&RequiredJobKey::AnyWorkflow(job.job.clone()));
    let exact = opts
        .exact_label_jobs
        .values()
        .any(|jobs| jobs.contains(job));
    match (required, exact) {
        (true, true) => "`requiredJobs` and `exactLabelJobs`",
        (true, false) => "`requiredJobs`",
        (false, true) => "`exactLabelJobs`",
        (false, false) => "the expected assignment",
    }
}

pub(in super::super) fn uncertainty(
    opts: &CompiledOptions,
    job: &WorkflowJob,
    reason: &str,
    fixed: Option<(&str, Option<(String, String)>)>,
) -> String {
    let job_id = &job.job;
    let Some((label, detail)) = fixed else {
        return format!("cannot verify runner label for job `{job_id}` ({reason}).");
    };
    let policy = expected_assignment_policy(opts, job);
    let remove = if policy.contains("exactLabelJobs") {
        format!("move the job to another allowed runner label and remove it from {policy}")
    } else {
        format!("remove the job from {policy}")
    };
    let (cause, fix) = match detail.as_ref().map(|(f, e)| (f.as_str(), e.as_str())) {
        Some(("strategy.matrix", expr)) => (
            format!("`strategy.matrix` is `{expr}`, not a static mapping"),
            "Replace `strategy.matrix` with a static YAML mapping whose axes are non-empty sequences"
                .to_owned(),
        ),
        Some((field, expr)) => {
            let ex = if matches!(field, "strategy.matrix.include" | "strategy.matrix.exclude") {
                "[{ os: ubuntu-latest }]"
            } else {
                "[1, 2]"
            };
            (
                format!("`{field}` is `{expr}`, not a static sequence"),
                format!("Replace `{field}` with a non-empty static YAML sequence (for example `{ex}`)"),
            )
        }
        None => (
            reason.to_owned(),
            format!("Provide a static non-empty matrix to verify {policy}"),
        ),
    };
    format!(
        "job `{job_id}` has fixed runner label `{label}`, but cannot verify that any matrix row survives for {policy} ({cause}). {fix}, or {remove} if a zero-row matrix is intended."
    )
}
