impl TypeVersions {
    pub fn observe_conditions(&mut self, package: &WorkspacePackage) {
        for map in package.exports.iter().chain(&package.imports) {
            self.collect_conditions(map);
        }
    }

    fn collect_conditions(&mut self, value: &serde_json::Value) {
        match value {
            serde_json::Value::Object(map) => {
                for (key, child) in map {
                    if let Some(range) = key.strip_prefix("types@").filter(|s| !s.is_empty()) {
                        self.conditions.entry(key.clone()).or_insert_with(|| {
                            // Subtract one disjunct at a time when partitioning unknown versions.
                            range
                                .split("||")
                                .filter_map(|part| Range::parse(part.trim()).ok())
                                .collect()
                        });
                    }
                    self.collect_conditions(child);
                }
            }
            serde_json::Value::Array(items) => {
                for item in items {
                    self.collect_conditions(item);
                }
            }
            _ => {}
        }
    }

    fn compiler(&self, importer: &Path) -> Option<&Version> {
        if self.compilers.is_empty() {
            return None;
        }
        importer
            .ancestors()
            .skip(1)
            .find_map(|dir| self.compilers.get(dir))
            .and_then(Option::as_ref)
    }
}

// Keep nested conditions and redirects on the same compiler. For an unknown
// compiler, retry the ordinary ordered lookup for each remaining version range.
// Splitting only at encountered conditions avoids enumerating key combinations.
struct CompilerConditions<'a> {
    ranges: &'a BTreeMap<String, Vec<Range>>,
    installed: Option<&'a Version>,
    current: Option<Range>,
    pending: Vec<Range>,
}

impl CompilerConditions<'_> {
    fn matches(&mut self, key: &str) -> bool {
        let Some(ranges) = self.ranges.get(key) else {
            return false;
        };
        if let Some(version) = self.installed {
            return ranges
                .iter()
                .any(|range| range.satisfies_with_prerelease(version, true));
        }
        for range in ranges {
            let current = self.current.get_or_insert_with(Range::any);
            if let Some(overlap) = current.intersect(range) {
                self.pending.extend(current.difference(range));
                *current = overlap;
                return true;
            }
        }
        false
    }
}
