use super::folder;
use super::join_expressions;
use no_mistakes_rule_kernel::validate_options::ConfigPath;
use serde_yaml::Value;

/// Every script with its config path and the folder it starts in.
pub(super) fn run_scripts(document: &Value) -> Vec<(ConfigPath, &str, Option<String>)> {
    let mut scripts = Vec::new();
    if let Some(jobs) = document.get("jobs").and_then(Value::as_mapping) {
        let workflow_folder = default_folder(document);
        for (name, job) in jobs {
            let at = ConfigPath::default()
                .key("jobs")
                .key(name.as_str().unwrap_or_default());
            scripts.extend(step_scripts(
                &at,
                job,
                default_folder(job).or(workflow_folder),
            ));
        }
    }
    if let Some(runs) = document.get("runs") {
        scripts.extend(step_scripts(&ConfigPath::default().key("runs"), runs, None));
    }
    scripts
}

fn step_scripts<'a>(
    at: &ConfigPath,
    value: &'a Value,
    default_folder: Option<&str>,
) -> Vec<(ConfigPath, &'a str, Option<String>)> {
    value
        .get("steps")
        .and_then(Value::as_sequence)
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(index, step)| {
            let script = step.get("run")?.as_str()?;
            let folder = folder::setting(step).or(default_folder).unwrap_or(".");
            let path = at.clone().key("steps").index(index).key("run");
            Some((
                path,
                script,
                folder::enter(Some(""), &join_expressions(folder)),
            ))
        })
        .collect()
}

fn default_folder(value: &Value) -> Option<&str> {
    folder::setting(value.get("defaults")?.get("run")?)
}
