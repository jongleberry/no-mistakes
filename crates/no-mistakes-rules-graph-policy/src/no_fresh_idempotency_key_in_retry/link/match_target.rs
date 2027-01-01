//! Target matching helpers for `Link`.

use super::CanonicalTarget;
use no_mistakes_core::codebase::rules::host::ResolvedModules;
use no_mistakes_core::codebase::ts_resolver::normalize_path;

pub(super) fn append_members(mut base: CanonicalTarget, extra: &[String]) -> CanonicalTarget {
    if extra.is_empty() {
        return base;
    }
    match &mut base {
        CanonicalTarget::Global(path) => {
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

fn full_export_path(export: &str, member_path: &[String]) -> String {
    if member_path.is_empty() {
        export.to_owned()
    } else {
        format!("{export}.{}", member_path.join("."))
    }
}

pub(super) fn matches_module_export(
    resolved: &ResolvedModules,
    actual: &CanonicalTarget,
    module: &str,
    export: &str,
) -> bool {
    match actual {
        CanonicalTarget::Global(_) => false,
        CanonicalTarget::RepoExport {
            file,
            export: actual_export,
            member_path,
        } => {
            let full = full_export_path(actual_export, member_path);
            let export_matches = full == export
                || (!export.starts_with("default") && full == format!("default.{export}"));
            export_matches
                && resolved
                    .files(module)
                    .is_some_and(|files| files.contains(&normalize_path(file)))
        }
        CanonicalTarget::External {
            module: actual_module,
            export: actual_export,
            member_path,
        } => {
            if actual_module != module {
                return false;
            }
            let full = full_export_path(actual_export, member_path);
            full == export
                || (!export.starts_with("default") && full == format!("default.{export}"))
        }
    }
}
