use super::{finding, incomplete, Parity, Path, PolicyDiagnostics, Value};
type Baseline = Option<[serde_json::Value; 2]>;

pub(super) struct Project<'a> {
    pub(super) root: &'a Path,
    pub(super) root_test: &'a Value,
    pub(super) object: &'a Value,
    pub(super) test: &'a Value,
    pub(super) name: &'a str,
}

pub(super) fn check(
    project: &Project<'_>,
    pair: &Parity,
    baseline: &mut Baseline,
    output: &mut PolicyDiagnostics,
) {
    let Project {
        root,
        root_test,
        object: project,
        test,
        name,
    } = project;
    let [left, right] = &pair.properties;
    let values = [test.property(left), test.property(right)];
    if unknown_values(root, pair, &values, project, name, output) {
        return;
    }
    match values {
        [None, None] => {}
        [Some(value), None] | [None, Some(value)] => output.findings.push(finding(
            root,
            project,
            name,
            format!(
                "test.{left} and test.{right} must be declared together (found {})",
                value.literal().unwrap()
            ),
        )),
        [Some(a), Some(b)] => {
            let values = [a.literal().unwrap().clone(), b.literal().unwrap().clone()];
            if pair.compare_root {
                compare_root(root, pair, &values, [&a, &b], root_test, name, output);
            } else if let Some(expected) = baseline {
                for (((key, actual), expected), location) in pair
                    .properties
                    .iter()
                    .zip(&values)
                    .zip(expected)
                    .zip([&a, &b])
                {
                    if actual != &*expected {
                        output.findings.push(finding(root, location, name,
                            format!("test.{key} must equal {expected} to match the first complete project")));
                    }
                }
            } else {
                *baseline = Some(values);
            }
        }
    }
}
fn unknown_values(
    root: &Path,
    pair: &Parity,
    values: &[Option<Value>; 2],
    project: &Value,
    name: &str,
    output: &mut PolicyDiagnostics,
) -> bool {
    let mut unknown = false;
    for (key, value) in pair.properties.iter().zip(values) {
        if let Some(value) = value {
            if value.literal().is_none() {
                let failure = incomplete(root, value, key, name);
                let affected = output.analysis_gaps.entry(failure.clone()).or_default();
                affected.extend(
                    values
                        .iter()
                        .map(|value| value.as_ref().unwrap_or(project).file.clone()),
                );
                output.incomplete.push(failure);
                unknown = true;
            }
        }
    }
    unknown
}
fn compare_root(
    root: &Path,
    pair: &Parity,
    values: &[serde_json::Value; 2],
    locations: [&Value; 2],
    root_test: &Value,
    name: &str,
    output: &mut PolicyDiagnostics,
) {
    for ((key, actual), location) in pair.properties.iter().zip(values).zip(locations) {
        let expected = root_test.property(key);
        if let Some(expected) = expected.as_ref().and_then(Value::literal) {
            if expected != actual {
                output.findings.push(finding(
                    root,
                    location,
                    name,
                    format!("test.{key} must match the root test.{key}"),
                ));
            }
            continue;
        }
        let failure = incomplete(root, expected.as_ref().unwrap_or(root_test), key, "<root>");
        output
            .analysis_gaps
            .entry(failure.clone())
            .or_default()
            .insert(location.file.clone());
        output.incomplete.push(failure);
    }
}
