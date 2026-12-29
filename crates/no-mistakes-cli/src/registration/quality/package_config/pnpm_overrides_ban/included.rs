use super::ClassifiedFinding;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_rules_quality::pnpm_overrides_ban::{finding, workspace_finding};
use std::path::Path;

pub(crate) fn included_override_findings(
    root: &Path,
    path: &Path,
    source: &str,
    sources: &SourceStore,
    files: &[std::path::PathBuf],
) -> Vec<ClassifiedFinding> {
    let root_yaml = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &no_mistakes_core::config::resolve(root, Path::new("pnpm-workspace.yaml")),
    );
    if no_mistakes_core::codebase::ts_resolver::normalize_path(path) != root_yaml {
        return Vec::new();
    }
    let Ok(resolved) =
        no_mistakes_core::codebase::workspaces::resolve_pnpm_include(root, source, |included| {
            // `resolve_pnpm_include` records every `None` in `load_errors` for `options.unanalyzable`.
            // ast-grep-ignore: no-discarded-source-read
            sources.read_path(included).ok()
        })
    else {
        return Vec::new();
    };
    let (mut findings, failed_sources) =
        super::unavailable_includes::collect(root, source, sources, files);
    let root_selected = files.iter().any(|candidate| {
        no_mistakes_core::codebase::ts_resolver::normalize_path(candidate)
            == no_mistakes_core::codebase::ts_resolver::normalize_path(path)
    });
    if root_selected
        && resolved
            .duplicates
            .iter()
            .any(|setting| setting == "overrides")
    {
        findings.push(ClassifiedFinding::Definite(finding(
            root,
            path,
            1,
            "setting \"overrides\" is claimed by more than one pnpm source",
        )));
    }
    if root_selected {
        for issue in resolved
            .load_errors
            .iter()
            .filter(|issue| issue.affects("overrides"))
        {
            // A selected source has a more precise read/parse diagnostic; retain
            // independent invalid grants and escape errors on the selected root.
            if failed_sources
                .iter()
                .any(|source| issue.message.contains(&format!("\"{source}\"")))
            {
                continue;
            }
            let mut note = finding(root, path, 1, issue.message.clone());
            note.target = Some("unanalyzable".to_owned());
            findings.push(ClassifiedFinding::Unanalyzable(note));
        }
    }
    for included in resolved.included_override_paths {
        let included_path = no_mistakes_core::codebase::ts_resolver::normalize_path(&included);
        let allowed = files.iter().any(|candidate| {
            no_mistakes_core::codebase::ts_resolver::normalize_path(candidate) == included_path
        });
        if !allowed {
            continue;
        }
        // The resolver emitted this exact Doc.path only after reading it through
        // this SourceStore, whose request-owned OnceLock retains that success.
        let text = sources
            .read_path(&included)
            .expect("resolved pnpm include retains its successful source read");
        findings.push(ClassifiedFinding::Definite(workspace_finding(
            root, &included, &text,
        )));
    }
    findings
}
