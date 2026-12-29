use super::policy::ExcludeEntry;
use super::{rel, ClassifiedFinding, RULE_ID};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub(crate) fn included_exclude(
    root: &Path,
    workspace: &Path,
    source: &str,
    sources: &SourceStore,
    fallback: Vec<ExcludeEntry>,
) -> (Vec<ExcludeEntry>, Vec<ClassifiedFinding>) {
    let Some(workspace_root) = workspace.parent() else {
        return (fallback, Vec::new());
    };
    let Ok(resolved) = no_mistakes_core::codebase::workspaces::resolve_pnpm_include(
        workspace_root,
        source,
        |path| {
            // `resolve_pnpm_include` records every missing include in `load_errors`.
            // ast-grep-ignore: no-discarded-source-read
            sources.read_path(path).ok()
        },
    ) else {
        return (fallback, Vec::new());
    };
    let file = rel(root, workspace);
    let mut notes = Vec::new();
    if resolved
        .duplicates
        .iter()
        .any(|setting| setting == "minimumReleaseAgeExclude")
    {
        notes.push(ClassifiedFinding::Definite(finding(
            file.clone(),
            format!(
                "{file}: setting \"minimumReleaseAgeExclude\" is claimed by more than one pnpm source"
            ),
        )));
    }
    for issue in resolved
        .load_errors
        .iter()
        .filter(|issue| issue.affects("minimumReleaseAgeExclude"))
    {
        let mut note = finding(file.clone(), format!("{file}: {}", issue.message));
        note.target = Some("unanalyzable".to_owned());
        notes.push(ClassifiedFinding::Unanalyzable(note));
    }
    let exclude = match resolved.release_age_exclude {
        no_mistakes_core::codebase::workspaces::ReleaseAgeExclude::FromRoot => fallback,
        no_mistakes_core::codebase::workspaces::ReleaseAgeExclude::Included(values) => values
            .iter()
            .map(|entry| match entry.as_str() {
                Some(name) => ExcludeEntry::Name(name.to_string()),
                None => ExcludeEntry::Other,
            })
            .collect(),
        no_mistakes_core::codebase::workspaces::ReleaseAgeExclude::Conflict => {
            vec![ExcludeEntry::Conflict]
        }
    };
    (exclude, notes)
}

fn finding(file: String, message: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file,
        line: 1,
        message,
        import: None,
        target: Some("minimumReleaseAgeExclude".to_string()),
    }
}
