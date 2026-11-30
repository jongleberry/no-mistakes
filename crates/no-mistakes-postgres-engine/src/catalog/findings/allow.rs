use super::{slash_normalize, table_key, AllowList, CatalogObjectRef, RuleFinding, TableKey};

impl AllowList {
    pub fn apply(self, catalog_path: &str, findings: Vec<RuleFinding>) -> Vec<RuleFinding> {
        self.apply_with(
            catalog_path,
            findings,
            |finding| finding,
            |finding| finding,
            &[],
        )
    }

    pub fn apply_with<T>(
        self,
        catalog_path: &str,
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
            let target = canonical_key(target);
            let mut matched = false;
            for (key, slot) in self.keys.iter().zip(&mut used) {
                if *key == target {
                    *slot = true;
                    matched = true;
                }
            }
            !matched
        });
        findings.extend(self.unused_findings(catalog_path, &used).map(wrap));
        findings
    }

    pub fn matching_objects<'a, const N: usize>(
        &'a self,
        objects: [&'a CatalogObjectRef; N],
    ) -> impl Iterator<Item = bool> + 'a {
        let rendered = objects.map(ToString::to_string);
        let keys = objects.map(TableKey::from_object);
        self.entries
            .iter()
            .zip(&self.table_keys)
            .map(move |(entry, key)| {
                objects.iter().zip(rendered.iter().zip(&keys)).any(
                    |(object, (target, target_key))| {
                        entry.object == *target
                            || key
                                .as_ref()
                                .is_some_and(|key| target_key.as_ref() == Some(key))
                            || matches!(object, CatalogObjectRef::Column { table, column }
                        if table_key::matches_column(&entry.object, table, column))
                    },
                )
            })
    }

    pub fn apply_objects(
        self,
        catalog_path: &str,
        findings: Vec<(CatalogObjectRef, RuleFinding)>,
    ) -> Vec<RuleFinding> {
        let mut used = vec![false; self.entries.len()];
        let mut findings: Vec<_> = findings
            .into_iter()
            .filter_map(|(object, finding)| {
                (!mark_used(&mut used, self.matching_objects([&object]))).then_some(finding)
            })
            .collect();
        findings.extend(self.unused_findings(catalog_path, &used));
        findings
    }

    fn unused_findings<'a>(
        &'a self,
        catalog_path: &str,
        used: &'a [bool],
    ) -> impl Iterator<Item = RuleFinding> + 'a {
        let path = slash_normalize(catalog_path);
        self.entries
            .iter()
            .zip(used)
            .filter(|(_, used)| !**used)
            .map(move |(entry, _)| RuleFinding {
                causes: Vec::new(),
                rule: self.rule_id.clone(),
                file: path.clone(),
                line: 1,
                message: format!(
                    "{path}: stale {} allow entry: {}",
                    self.rule_id, entry.object
                ),
                import: None,
                target: Some(entry.object.clone()),
            })
    }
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
