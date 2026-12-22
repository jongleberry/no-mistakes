//! The part of a scope that still sees an outer `env` definition. Step `env`
//! beats job `env`, which beats workflow `env`.

use serde_yaml::{Mapping, Value};

/// `owner` without the jobs and steps that redefine `name`. An overriding
/// step keeps its `env` values: they are evaluated against the outer value.
pub(crate) fn inheriting(owner: &Mapping, name: &str) -> Mapping {
    let mut out = owner.clone();
    if let Some(Value::Mapping(jobs)) = out.get_mut("jobs") {
        jobs.retain(|_, job| !overrides(job, name));
        for (_, job) in jobs.iter_mut() {
            if let Value::Mapping(job) = job {
                prune_steps(job, name);
            }
        }
    }
    prune_steps(&mut out, name);
    out
}

fn overrides(scope: &Value, name: &str) -> bool {
    scope
        .get("env")
        .and_then(Value::as_mapping)
        .is_some_and(|env| env.contains_key(name))
}

fn prune_steps(owner: &mut Mapping, name: &str) {
    let Some(Value::Sequence(steps)) = owner.get_mut("steps") else {
        return;
    };
    for step in steps {
        if !overrides(step, name) {
            continue;
        }
        let values = step
            .get("env")
            .and_then(Value::as_mapping)
            .map(|env| env.values().cloned().collect())
            .unwrap_or_default();
        let mut kept = Mapping::new();
        kept.insert("env".into(), Value::Sequence(values));
        *step = Value::Mapping(kept);
    }
}
