use super::{relation_suffix_key, LiveTables, SqlCreationNamespace};

use std::collections::BTreeSet;
#[derive(Clone)]
pub(crate) struct UnresolvedAdd {
    pub(crate) bare: String,
    pub(crate) schemas: Option<Vec<String>>,
    pub(crate) retired_schemas: BTreeSet<String>,
    pub(crate) column: String,
    pub(crate) generated: bool,
    pub(crate) missing_baseline: bool,
    pub(crate) replayed_bare: bool,
}
impl LiveTables<'_> {
    pub(in super::super) fn dropped(&mut self, key: String) {
        self.retire_unresolved_add(&key, None);
        self.absent.insert(self.baseline_key(&key));
    }

    pub(in super::super) fn retire_creation(&mut self, key: &str, scope: &SqlCreationNamespace) {
        if key == relation_suffix_key(key) {
            // A possible creation ends proof of absence without proving
            // which earlier ADD it superseded.
            match scope {
                SqlCreationNamespace::Ordered(path) => {
                    for schema in path {
                        self.absent.remove(&format!("{schema}.{key}"));
                    }
                    return;
                }
                SqlCreationNamespace::Unresolved => {
                    self.absent
                        .retain(|candidate| relation_suffix_key(candidate) != key);
                    return;
                }
                _ => {}
            }
        }
        let target = self.baseline_key(key);
        self.retire_unresolved_add(&target, None);
        self.absent.remove(&target);
    }

    fn baseline_key(&self, key: &str) -> String {
        if relation_suffix_key(key) == key {
            format!("{}.{key}", self.namespace.as_deref().unwrap_or("public"))
        } else {
            key.to_owned()
        }
    }

    // A guard can succeed against an excluded migration. Keep that possibility
    // separate from known tables so it cannot establish a definite violation.
    pub(in super::super) fn missing_add(&mut self, key: &str, column: &str, generated: bool) {
        let target = self.baseline_key(key);
        if self.complete_baseline
            || self.absent.contains(&target)
            || self.occupied_views.contains(&target)
        {
            return;
        }
        let bare = relation_suffix_key(&target);
        self.unresolved_adds.push(UnresolvedAdd {
            bare: bare.to_owned(),
            schemas: Some(vec![target[..target.len() - bare.len() - 1].to_owned()]),
            retired_schemas: Default::default(),
            column: column.to_owned(),
            generated,
            missing_baseline: true,
            replayed_bare: false,
        });
    }
}
