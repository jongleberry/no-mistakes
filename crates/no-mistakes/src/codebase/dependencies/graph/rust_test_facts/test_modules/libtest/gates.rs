use super::super::RustPackageMeta;
use super::{Candidate, TargetWalkOut};
impl Candidate<'_> {
    pub(super) fn apply_gates(
        &mut self,
        gates: &super::BTreeMap<String, Vec<Vec<String>>>,
        meta: &RustPackageMeta,
        out: &mut TargetWalkOut<'_>,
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
