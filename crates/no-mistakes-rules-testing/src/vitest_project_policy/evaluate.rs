use super::{
    exclude_finding, finding, incomplete, BTreeMap, BTreeSet, Kind, Options, Parity, Path, PathBuf,
    PolicyDiagnostics, Value,
};
mod assertions;
mod exclude;
mod parity;

pub(super) fn check(
    root: &Path,
    options: &Options,
    config: Value,
    allowed: &BTreeSet<PathBuf>,
) -> PolicyDiagnostics {
    let mut output = PolicyDiagnostics::default();
    let Some(root_test) = config.property("test") else {
        if options.enforces_project_literals() {
            record_unresolved_projects(root, &config, allowed, &mut output);
        }
        return output;
    };
    exclude::check(root, options, &root_test, "<root>", &mut output);
    if matches!(root_test.kind, Kind::Unknown) && !options.enforces_project_literals() {
        return output;
    }
    let Some(projects) = root_test.property("projects") else {
        return output;
    };
    let Kind::Array(projects) = &projects.kind else {
        record_unresolved_projects(root, &projects, allowed, &mut output);
        return output;
    };
    let mut baselines = vec![None; options.parity.len()];
    let enforce = options.enforces_project_literals();
    for (index, project) in projects.iter().enumerate() {
        let (test, inherits_root) = project_test(root, project, &root_test, index, &mut output);
        let name = test
            .property("name")
            .and_then(|value| {
                value
                    .literal()
                    .and_then(|value| value.as_str())
                    .map(str::to_string)
            })
            .unwrap_or_else(|| format!("#{}", index + 1));
        if !matches!(test.kind, Kind::Object(_, _)) {
            let failure = incomplete(root, project, "test", &name);
            let affected = output.analysis_gaps.entry(failure.clone()).or_default();
            affected.insert(test.file.clone());
            if inherits_root {
                record_inherited_policy_gaps(options, &root_test, affected);
            }
            output.incomplete.push(failure);
            continue;
        }
        exclude::check(root, options, &test, &name, &mut output);
        if !enforce {
            continue;
        }
        assertions::check(root, options, project, &test, &name, &mut output);
        for (pair, baseline) in options.parity.iter().zip(&mut baselines) {
            parity::check(
                &parity::Project {
                    root,
                    root_test: &root_test,
                    object: project,
                    test: &test,
                    name: &name,
                },
                pair,
                baseline,
                &mut output,
            );
        }
    }
    output
}

fn record_unresolved(
    root: &Path,
    value: &Value,
    property: &str,
    name: &str,
    output: &mut PolicyDiagnostics,
) {
    let failure = incomplete(root, value, property, name);
    output
        .analysis_gaps
        .entry(failure.clone())
        .or_default()
        .insert(value.file.clone());
    output.incomplete.push(failure);
}

fn record_unresolved_projects(
    root: &Path,
    value: &Value,
    allowed: &BTreeSet<PathBuf>,
    output: &mut PolicyDiagnostics,
) {
    let failure = incomplete(root, value, "test.projects", "<root>");
    output
        .analysis_gaps
        .insert(failure.clone(), allowed.clone());
    output.incomplete.push(failure);
}

fn record_inherited_policy_gaps(
    options: &Options,
    root_test: &Value,
    affected: &mut BTreeSet<PathBuf>,
) {
    let Kind::Object(fields, _) = &root_test.kind else {
        return;
    };
    let required = options.required.iter().filter_map(|(name, expected)| {
        let value = fields.get(name)?;
        let matches = value
            .literal()
            .is_some_and(|actual| assertions::literals_equal(actual, expected));
        (!matches).then_some(name)
    });
    // The root exclude check already evaluates the value an inheriting project would use.
    let policy_properties = required
        .chain(&options.forbidden)
        .chain(options.parity.iter().flat_map(|pair| &pair.properties))
        .map(String::as_str);
    affected.extend(
        policy_properties
            .filter(|name| can_inherit_property(name))
            .filter_map(|name| fields.get(name))
            .map(|value| value.file.clone()),
    );
}

fn project_test(
    root: &Path,
    project: &Value,
    root_test: &Value,
    index: usize,
    output: &mut PolicyDiagnostics,
) -> (Value, bool) {
    let mut test = project.property("test").unwrap_or_else(|| Value {
        kind: Kind::Object(BTreeMap::new(), false),
        ..project.clone()
    });
    match project.property("extends") {
        Some(value) if value.literal() == Some(&true.into()) => {
            return (inherit(root_test, &test), true);
        }
        Some(value) if value.literal() != Some(&false.into()) => {
            output.incomplete.push(incomplete(
                root,
                project,
                "extends",
                &format!("#{}", index + 1),
            ));
            if let Kind::Object(fields, _) = &test.kind {
                test.kind = Kind::Object(fields.clone(), true);
            }
        }
        _ => {}
    }
    (test, false)
}

fn can_inherit_property(name: &str) -> bool {
    !matches!(name, "name" | "projects" | "globalSetup")
}

fn inherit(root: &Value, project: &Value) -> Value {
    match (&root.kind, &project.kind) {
        (Kind::Object(base, base_unknown), Kind::Object(fields, unknown)) => {
            let mut merged = if *unknown {
                BTreeMap::new()
            } else {
                base.iter()
                    .filter(|(name, _)| can_inherit_property(name))
                    .map(|(name, value)| (name.clone(), value.clone()))
                    .collect()
            };
            merged.extend(fields.clone());
            Value {
                kind: Kind::Object(merged, *base_unknown || *unknown),
                ..project.clone()
            }
        }
        _ => project.unknown(),
    }
}
