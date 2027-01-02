//! Target matching helpers for `Link`.

use super::{CanonicalTarget, Link};
use std::path::Path;

pub(super) fn append_members(mut base: CanonicalTarget, extra: &[String]) -> CanonicalTarget {
    if extra.is_empty() {
        return base;
    }
    match &mut base {
        CanonicalTarget::Uncertain(path) | CanonicalTarget::Global(path) => {
            for seg in extra {
                path.push('.');
                path.push_str(seg);
            }
        }
        CanonicalTarget::RepoExport { member_path, .. }
        | CanonicalTarget::External { member_path, .. } => {
            member_path.extend(extra.iter().cloned());
        }
    }
    base
}

impl Link<'_> {
    pub(super) fn matches_module_export(
        &self,
        caller: &Path,
        actual: &CanonicalTarget,
        module: &str,
        export: &str,
    ) -> bool {
        if matches!(actual, CanonicalTarget::Uncertain(_)) {
            return false;
        }
        let mut parts = export.split('.');
        let name = parts.next().unwrap_or_default();
        let path: Vec<_> = parts.map(str::to_owned).collect();
        if let CanonicalTarget::External {
            module: source,
            export: imported,
            member_path,
        } = actual
        {
            if source == module {
                return imported == name && *member_path == path;
            }
        }
        // Compare the configured export's binding, not its spelling. A named
        // export and the same property on a default import are distinct.
        self.resolved
            .local_files(caller, module)
            .is_some_and(|files| {
                files.iter().any(|file| {
                    self.resolve_export(file, name, &mut Default::default())
                        .and_then(|base| self.with_members(base, &path))
                        .as_ref()
                        == Some(actual)
                })
            })
    }

    pub(super) fn with_members(
        &self,
        base: CanonicalTarget,
        members: &[String],
    ) -> Option<CanonicalTarget> {
        if let Some((name, rest)) = members.split_first() {
            match &base {
                CanonicalTarget::RepoExport { file, export, .. } if export == "*" => {
                    let target = self.resolve_export(file, name, &mut Default::default())?;
                    return self.with_members(target, rest);
                }
                CanonicalTarget::External { module, export, .. } if export == "*" => {
                    return Some(CanonicalTarget::External {
                        module: module.clone(),
                        export: name.clone(),
                        member_path: rest.to_vec(),
                    });
                }
                _ => {}
            }
        }
        Some(append_members(base, members))
    }
}
