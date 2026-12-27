use crate::run_scripts::scalar_name;
use serde_yaml::{Mapping, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Default)]
pub(super) struct StepEnv {
    pub(super) names: BTreeSet<String>,
    pub(super) unknown: bool,
    pub(super) env_mapping_unknown: bool,
}

impl StepEnv {
    fn merge(&self, mapping: Option<&Mapping>, malformed: bool) -> Self {
        let mut names = self.names.clone();
        let mut unknown = self.unknown || malformed;
        let mut env_mapping_unknown = self.env_mapping_unknown || malformed;
        if let Some(mapping) = mapping {
            for key in mapping.keys() {
                match key.as_str() {
                    Some("<<") | None => {
                        unknown = true;
                        env_mapping_unknown = true;
                    }
                    Some(name) => {
                        names.insert(name.to_string());
                    }
                }
            }
        }
        Self {
            names,
            unknown,
            env_mapping_unknown,
        }
    }
}

pub(super) fn workflow_steps(value: &Value, action: bool) -> BTreeMap<(String, usize), StepEnv> {
    if action {
        return composite_steps(value);
    }
    let mut out = BTreeMap::new();
    let workflow = env_state(value);
    let Some(jobs) = value.get("jobs").and_then(Value::as_mapping) else {
        return out;
    };
    for (id, job) in jobs {
        let Some(job) = job.as_mapping() else {
            continue;
        };
        let (mapping, malformed) = env_mapping(job);
        let job_env = workflow.merge(mapping, malformed);
        let Some(steps) = job.get("steps").and_then(Value::as_sequence) else {
            continue;
        };
        let job_name = scalar_name(id);
        // An earlier step can export any name for the ones after it.
        let mut exported = false;
        for (index, step) in steps.iter().enumerate() {
            let mut env = step
                .as_mapping()
                .map(|step| {
                    let (mapping, malformed) = env_mapping(step);
                    job_env.merge(mapping, malformed)
                })
                .unwrap_or(StepEnv {
                    names: job_env.names.clone(),
                    unknown: true,
                    env_mapping_unknown: true,
                });
            env.unknown |= exported;
            exported |= can_export(step);
            out.insert((job_name.clone(), index + 1), env);
        }
    }
    out
}

fn can_export(step: &Value) -> bool {
    step.get("uses").is_some() || step.get("run").and_then(Value::as_str).is_some_and(exports)
}

pub(super) fn exports(run: &str) -> bool {
    run.contains("GITHUB_ENV") || run.contains("github.env")
}

fn composite_steps(value: &Value) -> BTreeMap<(String, usize), StepEnv> {
    let mut out = BTreeMap::new();
    let caller = StepEnv {
        names: BTreeSet::new(),
        unknown: true,
        env_mapping_unknown: false,
    };
    let Some(steps) = value
        .get("runs")
        .and_then(|runs| runs.get("steps"))
        .and_then(Value::as_sequence)
    else {
        return out;
    };
    for (index, step) in steps.iter().enumerate() {
        let env = step
            .as_mapping()
            .map(|step| {
                let (mapping, malformed) = env_mapping(step);
                caller.merge(mapping, malformed)
            })
            .unwrap_or_else(|| caller.clone());
        out.insert((String::new(), index + 1), env);
    }
    out
}

fn env_state(owner: &Value) -> StepEnv {
    owner.as_mapping().map_or_else(StepEnv::default, |mapping| {
        let (env, malformed) = env_mapping(mapping);
        StepEnv::default().merge(env, malformed)
    })
}

fn env_mapping(owner: &Mapping) -> (Option<&Mapping>, bool) {
    match owner.get("env") {
        None | Some(Value::Null) => (None, false),
        Some(value) => (value.as_mapping(), !value.is_mapping()),
    }
}
