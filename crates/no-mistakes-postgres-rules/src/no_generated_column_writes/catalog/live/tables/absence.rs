use super::{relation_suffix_key, LiveTables, SqlCreationNamespace};

use std::collections::BTreeSet;
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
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

    // Split only the affected schema out of a multi-candidate ADD.
    pub(in super::super) fn transfer_adds(
        &mut self,
        key: &str,
        destination: &str,
        rename: Option<(&str, &str)>,
    ) {
        let source = self.baseline_key(key);
        let bare = relation_suffix_key(&source);
        let schema = &source[..source.len() - bare.len() - 1];
        let moved = self.copy_adds(bare, destination, rename, |add| add.matches_schema(schema));
        self.retire_unresolved_add(&source, rename.map(|(old, _)| old));
        self.unresolved_adds.extend(moved);
    }

    pub(super) fn copy_adds(
        &self,
        bare: &str,
        destination: &str,
        rename: Option<(&str, &str)>,
        matches: impl Fn(&UnresolvedAdd) -> bool,
    ) -> Vec<UnresolvedAdd> {
        let destination = self.baseline_key(destination);
        let dest = relation_suffix_key(&destination);
        let mut moved = Vec::new();
        for add in &self.unresolved_adds {
            if add.bare == bare && matches(add) && rename.is_none_or(|(old, _)| add.column == old) {
                moved.push(UnresolvedAdd {
                    bare: dest.to_owned(),
                    schemas: Some(vec![
                        destination[..destination.len() - dest.len() - 1].to_owned()
                    ]),
                    retired_schemas: Default::default(),
                    column: rename.map_or_else(|| add.column.clone(), |(_, new)| new.to_owned()),
                    replayed_bare: false,
                    ..add.clone()
                });
            }
        }
        moved
    }

    fn baseline_key(&self, key: &str) -> String {
        if relation_suffix_key(key) == key {
            format!("{}.{key}", self.namespace.as_deref().unwrap_or("public"))
        } else {
            key.to_owned()
        }
    }

    pub(super) fn record_earlier(
        &mut self,
        scope: Option<&SqlCreationNamespace>,
        key: &str,
        winner: &str,
        column: &str,
        generated: bool,
    ) {
        let Some(SqlCreationNamespace::Ordered(path)) = scope else {
            return;
        };
        if key != relation_suffix_key(key) || winner == key || winner.starts_with("pg_temp.") {
            return;
        }
        for schema in path {
            let candidate = format!("{schema}.{key}");
            if candidate == winner || self.occupied_views.contains(&candidate) {
                break;
            }
            self.missing_add(&candidate, column, generated);
        }
    }

    pub(super) fn excludes_baseline(&self, target: &str) -> bool {
        let bare = relation_suffix_key(target);
        let schema = &target[..target.len() - bare.len() - 1];
        self.absent.contains(target)
            || self
                .fresh_schemas
                .get(schema)
                .is_some_and(|incoming| !incoming.contains(bare))
    }

    // A guard can succeed against an excluded migration. Keep that possibility
    // separate from known tables so it cannot establish a definite violation.
    pub(in super::super) fn missing_add(&mut self, key: &str, column: &str, generated: bool) {
        let target = self.baseline_key(key);
        let bare = relation_suffix_key(&target);
        let schema = &target[..target.len() - bare.len() - 1];
        if self.complete_baseline
            || self.excludes_baseline(&target)
            || self.occupied_views.contains(&target)
        {
            return;
        }
        self.unresolved_adds.push(UnresolvedAdd {
            bare: bare.to_owned(),
            schemas: Some(vec![schema.to_owned()]),
            retired_schemas: Default::default(),
            column: column.to_owned(),
            generated,
            missing_baseline: true,
            replayed_bare: false,
        });
    }
}

impl UnresolvedAdd {
    pub(crate) fn matches_schema(&self, schema: &str) -> bool {
        !self.retired_schemas.contains(schema)
            && self
                .schemas
                .as_ref()
                .is_none_or(|schemas| schemas.iter().any(|candidate| candidate == schema))
    }
}
