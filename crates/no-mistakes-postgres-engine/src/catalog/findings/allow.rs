use super::{slash_normalize, AllowList, RuleFinding};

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
        consumed: &[String],
    ) -> Vec<T> {
        let path = slash_normalize(catalog_path);
        let mut used = vec![false; self.entries.len()];
        for (entry, slot) in self.entries.iter().zip(&mut used) {
            if consumed.iter().any(|object| object == &entry.object) {
                *slot = true;
            }
        }
        findings.retain(|finding_value| {
            let Some(target) = finding(finding_value).target.as_deref() else {
                return true;
            };
            let mut matched = false;
            for (entry, slot) in self.entries.iter().zip(&mut used) {
                if entry.object == target {
                    *slot = true;
                    matched = true;
                }
            }
            !matched
        });
        for (index, was_used) in used.into_iter().enumerate() {
            if was_used {
                continue;
            }
            let entry = &self.entries[index];
            findings.push(wrap(RuleFinding {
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
            }));
        }
        findings
    }
}
