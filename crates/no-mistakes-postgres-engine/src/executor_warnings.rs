use std::collections::BTreeMap;
pub mod calls;

pub fn omitted_names(
    import_specifier: &str,
    executor_names: Option<Vec<String>>,
    exclusions: &[String],
) -> Vec<String> {
    let mut omitted = if let Some(names) =
        executor_names.filter(|names| !names.is_empty() && !import_specifier.is_empty())
    {
        ["query", "read", "write"]
            .into_iter()
            .filter(|name| !names.iter().any(|configured| configured == name))
            .map(str::to_string)
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    omitted.extend(exclusions.iter().cloned());
    omitted.sort();
    omitted.dedup();
    omitted
}

pub fn append_warnings(
    warnings: &mut Vec<String>,
    label: &str,
    import_specifier: &str,
    exclusions: &[String],
    examples: Vec<(String, (String, u32))>,
    complete: bool,
) {
    let mut first = BTreeMap::new();
    for (name, site) in examples {
        first
            .entry(name)
            .and_modify(|existing| {
                if site < *existing {
                    *existing = site.clone();
                }
            })
            .or_insert(site);
    }
    for name in exclusions {
        if !["query", "read", "write"].contains(&name.as_str())
            || (complete && !first.contains_key(name))
        {
            warnings.push(format!(
                    "{}: excludeExecutorNames entry `{name}` is unused: it is not a default executor [query, read, write], or is never imported and called from the configured module in scoped files. Remove the entry or correct its spelling and scope. Unused exclusions can hide configuration mistakes.",
                    label
                ));
        }
    }
    for (name, (file, line)) in first {
        if exclusions.contains(&name) {
            continue;
        }
        warnings.push(format!(
                "{}: executorNames replaces the defaults [query, read, write] and omits `{name}`, imported from `{}` and called at {file}:{line}; this call is not selected by this executor list. Use extraExecutorNames instead to extend the defaults, add `{name}` to executorNames, or list `{name}` in excludeExecutorNames to acknowledge an intentional exclusion.",
                label, import_specifier
            ));
    }
}
