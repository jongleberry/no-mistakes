use super::*;

pub(super) fn check(
    root: &Path,
    options: &Options,
    project: &Value,
    test: &Value,
    name: &str,
    output: &mut Diagnostics,
) {
    for (property, required) in &options.required {
        match test.property(property) {
            Some(value) if value.literal().is_none() => {
                record_unresolved(root, &value, property, name, output);
            }
            Some(value)
                if value
                    .literal()
                    .is_some_and(|actual| literals_equal(actual, required)) => {}
            value => output.findings.push(finding(
                root,
                value.as_ref().unwrap_or(project),
                name,
                format!("test.{property} must equal {required}"),
            )),
        }
    }
    for property in &options.forbidden {
        if let Some(value) = test.property(property) {
            if matches!(value.kind, Kind::Unknown) {
                record_unresolved(root, &value, property, name, output);
            } else {
                output.findings.push(finding(
                    root,
                    &value,
                    name,
                    format!("test.{property} is forbidden"),
                ));
            }
        }
    }
}

fn record_unresolved(
    root: &Path,
    value: &Value,
    property: &str,
    name: &str,
    output: &mut Diagnostics,
) {
    let failure = incomplete(root, value, property, name);
    output
        .analysis_gaps
        .entry(failure.clone())
        .or_default()
        .insert(value.file.clone());
    output.incomplete.push(failure);
}

fn literals_equal(actual: &serde_json::Value, expected: &serde_json::Value) -> bool {
    match (actual.as_number(), expected.as_number()) {
        (Some(actual), Some(expected)) => actual.as_f64() == expected.as_f64(),
        _ => actual == expected,
    }
}
