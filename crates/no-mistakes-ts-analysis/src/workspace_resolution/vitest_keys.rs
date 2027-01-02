// Index manifest keys, not specifiers. A single pattern can match many imports,
// and an ordinary exact match must still shadow a conditional pattern.
type VitestKeys = std::collections::BTreeMap<PathBuf, std::collections::BTreeSet<String>>;

impl IndexedWorkspaceMap {
    fn vitest_key(&self, package: &WorkspacePackage, key: &str, browser: bool) -> bool {
        self.vitest_keys(browser)
            .get(&package.dir)
            .is_some_and(|keys| keys.contains(key))
    }

    // The admission pass and every project share the same loaded manifests.
    fn vitest_keys(&self, browser: bool) -> &VitestKeys {
        // Node-only workspaces never index node/default maps. Browser mode
        // can skip a node branch even without any custom condition keys.
        let index = &self.indexes.vitest_conditions[usize::from(browser)];
        index.get_or_init(|| {
            let mut keys = VitestKeys::new();
            for package in self.packages.iter().chain(&self.root_package) {
                let mut record = |key: &str, value: &serde_json::Value| {
                    if has_runner_key(value, browser) {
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

fn has_runner_key(value: &serde_json::Value, browser: bool) -> bool {
    match value {
        serde_json::Value::Array(items) => items.iter().any(|item| has_runner_key(item, browser)),
        serde_json::Value::Object(map) => map.iter().any(|(key, target)| {
            match key.as_str() {
                "node" if browser => true,
                "import" | "require" | "node" | "types" | "default" => has_runner_key(target, browser),
                _ => true,
            }
        }),
        _ => false,
    }
}

impl WorkspaceMap {
    /// Whether any package `exports` or `imports` shape can resolve to a
    /// different file under runner conditions than a plain Node resolution,
    /// so an unreadable Jest environment can matter at all.
    pub fn has_runner_conditional_targets(&self) -> bool {
        for package in self.packages.iter().chain(&self.root_package) {
            let mut conditional = |value: &serde_json::Value| has_runner_key(value, true);
            if let Some(exports) = &package.exports {
                if let Some(map) = exports
                    .as_object()
                    .filter(|map| map.keys().any(|k| k.starts_with('.')))
                {
                    if map.values().any(&mut conditional) {
                        return true;
                    }
                } else if conditional(exports) {
                    return true;
                }
            }
            if let Some(map) = package
                .imports
                .as_ref()
                .and_then(serde_json::Value::as_object)
            {
                if map.values().any(&mut conditional) {
                    return true;
                }
            }
        }
        false
    }
}
