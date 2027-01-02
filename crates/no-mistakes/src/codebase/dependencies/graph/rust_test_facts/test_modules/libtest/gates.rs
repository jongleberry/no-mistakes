use super::super::RustPackageMeta;
use super::{Candidate, TargetWalkOut};
use std::sync::Arc;

impl Candidate<'_> {
    pub(super) fn apply_gates(
        &mut self,
        gates: &super::BTreeMap<String, Vec<Vec<String>>>,
        meta: &RustPackageMeta,
        out: &mut TargetWalkOut<'_>,
        whole_target: &mut Option<Arc<[String]>>,
    ) -> bool {
        let host = meta.proc_macro && self.target.target_flag == "--lib";
        let active = |feature: &String| {
            meta.features.active.contains(feature) || (host && meta.features.host.contains(feature))
        };
        for feature in &self.inherited {
            if !active(feature) {
                out.disabled.insert(self.file.to_owned(), feature.clone());
                return false;
            }
            if !meta.features.defaults.contains(feature) {
                self.target.features.push(feature.clone());
            }
        }
        // Dispatch can remove a filter after the walk. Share the active
        // non-default gates once per target, including its sibling modules.
        if self.target.module_path.is_some() && !gates.is_empty() {
            let features = whole_target.get_or_insert_with(|| {
                gates
                    .values()
                    .flatten()
                    .filter(|declaration| declaration.iter().all(active))
                    .flatten()
                    .filter(|feature| !meta.features.defaults.contains(*feature))
                    .cloned()
                    .collect()
            });
            self.target.whole_target_features = Some(Arc::clone(features));
        }
        for (prefix, declarations) in gates {
            let under = |path: &str| {
                path == prefix
                    || path
                        .strip_prefix(prefix)
                        .is_some_and(|rest| rest.starts_with("::"))
            };
            let inside =
                under(&self.prefix) || self.target.module_path.as_deref().is_some_and(under);
            let matches = |name: &String| {
                under(&if self.prefix.is_empty() {
                    name.clone()
                } else {
                    format!("{}::{name}", self.prefix)
                })
            };
            let all = !self.names.is_empty() && self.names.iter().all(matches);
            if self.target.module_path.is_some()
                && !inside
                && !self.names.iter().any(matches)
                && !self.inline.iter().any(|(parent, name)| {
                    matches(
                        &parent
                            .iter()
                            .chain([name])
                            .cloned()
                            .collect::<Vec<_>>()
                            .join("::"),
                    )
                })
            {
                continue;
            }
            // An unknown predicate has no proven missing requirement. Any
            // viable declaration keeps the shared module path selectable.
            let mut viable = false;
            let mut missing = None;
            for features in declarations {
                if let Some(feature) = features.iter().find(|f| !active(f)) {
                    missing = Some(feature);
                    continue;
                }
                viable = true;
                self.target.features.extend(
                    features
                        .iter()
                        .filter(|f| !meta.features.defaults.contains(*f))
                        .cloned(),
                );
            }
            if !viable && (inside || all) {
                if let Some(feature) = missing {
                    out.disabled.insert(self.file.to_owned(), feature.clone());
                    return false;
                }
            }
        }
        true
    }
}
