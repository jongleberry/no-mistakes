use serde_yaml::{Mapping, Value};

#[derive(Clone)]
pub struct RunScript {
    pub job: String,
    pub step: usize,
    pub script: String,
    pub composite: bool,
    pub custom_working_dir: bool,
    /// The step's shell reads `\"` as an escaped quote.
    pub bourne: bool,
}

pub use no_mistakes_actions_engine::bourne::{assume_bourne, is_bourne_shell, is_bourne_step};

pub fn run_scripts(action: bool, value: &Value) -> Vec<RunScript> {
    if action {
        return composite_scripts(value);
    }
    let Some(jobs) = value.get("jobs").and_then(Value::as_mapping) else {
        return Vec::new();
    };
    let workflow_dir = value
        .as_mapping()
        .and_then(|root| run_default(root, "working-directory"));
    let mut out = Vec::new();
    for (id, job_value) in jobs {
        let Some(job) = job_value.as_mapping() else {
            continue;
        };
        let Some(steps) = mapping_get(job, "steps").and_then(Value::as_sequence) else {
            continue;
        };
        let job_dir = run_default(job, "working-directory").or(workflow_dir);
        let shell = run_default(job, "shell").or_else(|| run_default(value.as_mapping()?, "shell"));
        let defaults = Defaults {
            dir: job_dir,
            shell: shell.and_then(Value::as_str),
            bourne: assume_bourne(job),
        };
        push_scripts(&scalar_name(id), steps, false, &defaults, &mut out);
    }
    out
}

fn composite_scripts(value: &Value) -> Vec<RunScript> {
    if value
        .get("runs")
        .and_then(|runs| runs.get("using"))
        .and_then(Value::as_str)
        != Some("composite")
    {
        return Vec::new();
    }
    let Some(steps) = value
        .get("runs")
        .and_then(|runs| runs.get("steps"))
        .and_then(Value::as_sequence)
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let defaults = Defaults {
        dir: None,
        shell: None,
        bourne: true,
    };
    push_scripts("", steps, true, &defaults, &mut out);
    out
}

/// What a step of the job takes when it does not say itself.
struct Defaults<'a> {
    dir: Option<&'a Value>,
    shell: Option<&'a str>,
    bourne: bool,
}

fn push_scripts(
    job: &str,
    steps: &[Value],
    composite: bool,
    defaults: &Defaults<'_>,
    out: &mut Vec<RunScript>,
) {
    for (index, step) in steps.iter().enumerate() {
        let Some(step) = step.as_mapping() else {
            continue;
        };
        let Some(script) = mapping_get(step, "run").and_then(Value::as_str) else {
            continue;
        };
        out.push(RunScript {
            job: if composite {
                String::new()
            } else {
                job.to_string()
            },
            step: index + 1,
            script: script.to_string(),
            composite,
            custom_working_dir: mapping_get(step, "working-directory")
                .or(defaults.dir)
                .is_some(),
            bourne: is_bourne_step(
                mapping_get(step, "shell")
                    .and_then(Value::as_str)
                    .or(defaults.shell),
                defaults.bourne,
            ),
        });
    }
}

pub fn scalar_name(key: &Value) -> String {
    match key {
        Value::String(name) if !name.is_empty() => name.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(value) => value.to_string(),
        _ => "job".to_string(),
    }
}

fn mapping_get<'a>(map: &'a Mapping, key: &str) -> Option<&'a Value> {
    map.get(Value::String(key.to_owned()))
}

pub(crate) fn run_default<'a>(owner: &'a Mapping, key: &str) -> Option<&'a Value> {
    owner
        .get("defaults")
        .and_then(|defaults| defaults.get("run"))
        .and_then(|run| run.get(key))
}
