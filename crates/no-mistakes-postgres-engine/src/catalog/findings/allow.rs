use super::{table_key, AllowList, CatalogObjectRef, RuleFinding};

impl AllowList {
    /// Report unused entries at their lines in the config.
    pub fn with_config_entries(
        mut self,
        config: no_mistakes_rule_kernel::config_entries::ConfigEntries,
    ) -> Self {
        self.config = config;
        self
    }

    pub fn matching_entries<'a, const N: usize>(
        &'a self,
        objects: [&'a str; N],
    ) -> impl Iterator<Item = bool> + 'a {
        let targets = objects.map(canonical_key);
        self.keys
            .iter()
            .zip(&self.ambiguous_columns)
            .map(move |(key, ambiguous)| !ambiguous && targets.contains(key))
    }

    pub fn entry_keys(&self) -> impl Iterator<Item = (usize, &str)> + '_ {
        self.keys.iter().map(String::as_str).enumerate()
    }

    pub fn entry_objects(&self) -> impl Iterator<Item = (usize, &str)> + '_ {
        self.entries
            .iter()
            .enumerate()
            .map(|(index, entry)| (index, entry.object.as_str()))
    }

    pub fn valid_column_selector(selector: &str) -> bool {
        table_key::column_splits(selector).next().is_some()
    }

    pub fn has_column_selectors(&self) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.object.starts_with("column:"))
    }

    pub fn column_selector_is_ambiguous(&self, index: usize) -> bool {
        self.ambiguous_columns[index]
    }

    pub fn apply(self, findings: Vec<RuleFinding>) -> Vec<RuleFinding> {
        self.apply_with(findings, |finding| finding, |finding| finding, &[])
    }

    pub fn apply_with<T>(
        self,
        mut findings: Vec<T>,
        finding: impl Fn(&T) -> &RuleFinding,
        wrap: impl Fn(RuleFinding) -> T,
        consumed: &[usize],
    ) -> Vec<T> {
        let mut used = vec![false; self.entries.len()];
        for &index in consumed {
            used[index] = true;
        }
        findings.retain(|finding_value| {
            let Some(target) = finding(finding_value).target.as_deref() else {
                return true;
            };
            !mark_used(&mut used, self.matching_entries([target]))
        });
        findings.extend(self.unused_findings(&used).map(wrap));
        findings
    }

    pub fn matching_objects<'a, const N: usize>(
        &'a self,
        objects: [&'a CatalogObjectRef; N],
    ) -> impl Iterator<Item = bool> + 'a {
        let targets = objects.map(|object| {
            (!matches!(object, CatalogObjectRef::Column { .. }))
                .then(|| canonical_key(&object.to_string()))
        });
        self.entries
            .iter()
            .zip(self.keys.iter().zip(&self.ambiguous_columns))
            .map(move |(entry, (key, ambiguous))| {
                !ambiguous
                    && objects
                        .iter()
                        .zip(&targets)
                        .any(|(object, target)| match object {
                            CatalogObjectRef::Column { table, column } => {
                                table_key::matches_column(&entry.object, table, column)
                            }
                            _ => target.as_ref() == Some(key),
                        })
            })
    }

    pub fn apply_objects(self, findings: Vec<(CatalogObjectRef, RuleFinding)>) -> Vec<RuleFinding> {
        self.apply_objects_with_deferred(findings, &[])
    }

    pub fn apply_objects_with_deferred(
        self,
        findings: Vec<(CatalogObjectRef, RuleFinding)>,
        deferred: &[CatalogObjectRef],
    ) -> Vec<RuleFinding> {
        let mut used = vec![false; self.entries.len()];
        if self.audit_unused && !used.is_empty() {
            for object in deferred {
                mark_used(&mut used, self.matching_objects([object]));
            }
        }
        let mut findings: Vec<_> = findings
            .into_iter()
            .filter_map(|(object, finding)| {
                (!mark_used(&mut used, self.matching_objects([&object]))).then_some(finding)
            })
            .collect();
        findings.extend(self.unused_findings(&used));
        findings
    }

    fn unused_findings<'a>(&'a self, used: &'a [bool]) -> impl Iterator<Item = RuleFinding> + 'a {
        self.entries
            .iter()
            .zip(used)
            .enumerate()
            .filter(|(_, (_, used))| self.audit_unused && !**used)
            .map(|(index, _)| self.stale_entry(index))
    }

    pub fn stale_entry(&self, index: usize) -> RuleFinding {
        let object = &self.entries[index].object;
        self.config.stale(&self.rule_id, "allow", index, object)
    }

    /// The config location of the entry at `index`, for a rule that rejects the entry itself.
    pub fn entry_finding(&self, index: usize, message: String) -> RuleFinding {
        let target = self.entries[index].object.clone();
        self.config
            .finding(&self.rule_id, ("allow", index), message, target)
    }
}

pub fn mark_used(used: &mut [bool], matches: impl Iterator<Item = bool>) -> bool {
    let mut found = false;
    for (used, entry_matches) in used.iter_mut().zip(matches) {
        if entry_matches {
            *used = true;
            found = true;
        }
    }
    found
}

pub fn canonical_key(object: &str) -> String {
    use super::super::names::normalize_table_name as table_key;
    let Ok(parsed) = object.parse::<CatalogObjectRef>() else {
        return object.to_string();
    };
    match parsed {
        CatalogObjectRef::Table(table) => CatalogObjectRef::Table(table_key(&table)),
        CatalogObjectRef::Column { table, column } => CatalogObjectRef::Column {
            table: table_key(&table),
            column,
        },
        CatalogObjectRef::Index { table, index } => CatalogObjectRef::Index {
            table: table_key(&table),
            index,
        },
        CatalogObjectRef::Trigger { table, trigger } => CatalogObjectRef::Trigger {
            table: table_key(&table),
            trigger,
        },
        CatalogObjectRef::Constraint { table, name } => CatalogObjectRef::Constraint {
            table: table_key(&table),
            name,
        },
        other => other,
    }
    .to_string()
}
