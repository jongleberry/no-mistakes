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
        for object in consumed {
            mark_used(&mut used, self.matching_entries([object]));
        }
        findings.retain(|finding_value| {
            let Some(target) = finding(finding_value).target.as_deref() else {
                return true;
            };
            !mark_used(&mut used, self.matching_entries([target]))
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

fn mark_used(used: &mut [bool], matches: impl Iterator<Item = bool>) -> bool {
    let mut matched = false;
    for (used, entry_matches) in used.iter_mut().zip(matches) {
        if entry_matches {
            *used = true;
            matched = true;
        }
    }
    matched
}
