use super::super::RustPackageMeta;
use super::{Candidate, TargetWalkOut};
impl Candidate<'_> {
    pub(super) fn apply_gates(
        &mut self,
        gates: &[(String, String)],
        meta: &RustPackageMeta,
        out: &mut TargetWalkOut<'_>,
    ) -> bool {
        for (prefix, feature) in gates {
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
            if !inside
                && !self.names.iter().any(matches)
                && !self.inline.iter().any(|module| {
                    matches(
                        &module
                            .parent
                            .iter()
                            .chain([&module.name])
                            .cloned()
                            .collect::<Vec<_>>()
                            .join("::"),
                    )
                })
            {
                continue;
            }
            if !meta.features.active.contains(feature) && (inside || all) {
                out.disabled.insert(self.file.to_owned(), feature.clone());
                return false;
            }
            if meta.features.active.contains(feature) && !meta.features.defaults.contains(feature) {
                self.target.features.push(feature.clone());
            }
        }
        true
    }
}
