// Index manifest keys, not specifiers. A single pattern can match many imports,
// and an ordinary exact match must still shadow a conditional pattern.
type VitestKeys = std::collections::BTreeMap<PathBuf, std::collections::BTreeSet<String>>;

impl IndexedWorkspaceMap {
    fn vitest_key(&self, package: &WorkspacePackage, key: &str) -> bool {
        self.vitest_keys()
            .get(&package.dir)
            .is_some_and(|keys| keys.contains(key))
    }

    // The admission pass and every project share the same loaded manifests.
    fn vitest_keys(&self) -> &VitestKeys {
        self.indexes.vitest_conditions.get_or_init(|| {
            let mut keys = VitestKeys::new();
            for package in self.packages.iter().chain(&self.root_package) {
                let mut record = |key: &str, value: &serde_json::Value| {
                    if has_runner_key(value) {
                        keys.entry(package.dir.clone())
                            .or_default()
                            .insert(key.to_owned());
                    }
                };
                if let Some(exports) = &package.exports {
                    if let Some(map) = exports
                        .as_object()
                        .filter(|map| map.keys().any(|k| k.starts_with('.')))
                    {
                        for (key, value) in map {
                            record(key, value);
                        }
                    } else {
                        record(".", exports);
                    }
                }
                if let Some(map) = package
                    .imports
                    .as_ref()
                    .and_then(serde_json::Value::as_object)
                {
                    for (key, value) in map {
                        record(key, value);
                    }
                }
            }
            keys
        })
    }
}

fn has_runner_key(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Array(items) => items.iter().any(has_runner_key),
        serde_json::Value::Object(map) => map.iter().any(|(key, target)| {
            !matches!(
                key.as_str(),
                "import" | "require" | "node" | "types" | "default"
            ) || has_runner_key(target)
        }),
        _ => false,
    }
}
