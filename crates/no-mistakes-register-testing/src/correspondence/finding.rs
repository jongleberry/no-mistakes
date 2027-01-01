use super::{
    profiles, Application, ClassifiedFinding, EdgeKind, FindingKind, Language, Path, RuleFinding,
    RULE_ID,
};
use no_mistakes_core::codebase::ts_source::relative_slash_path;

pub(super) fn subject_edge(language: Language, kind: EdgeKind) -> bool {
    match language {
        Language::Rust => kind == EdgeKind::RustUse,
        Language::TypeScript => matches!(
            kind,
            EdgeKind::Import
                | EdgeKind::Require
                | EdgeKind::ConditionalRequire
                | EdgeKind::DynamicImport
                | EdgeKind::ConditionalDynamicImport
                | EdgeKind::WorkspaceImport
                | EdgeKind::TypeImport
                | EdgeKind::WorkspaceTypeImport
        ),
        _ => profiles::frontend_edges(language).is_some_and(|edges| edges.contains(&kind)),
    }
}

impl Application<'_> {
    pub(super) fn unanalyzable(
        &self,
        file: &Path,
        kind: FindingKind,
        message: &str,
    ) -> ClassifiedFinding {
        let mut entry = self.finding(file, 1, kind, message, None);
        entry.finding.target = Some("unanalyzable".to_owned());
        entry
    }

    pub(super) fn finding(
        &self,
        file: &Path,
        line: usize,
        kind: FindingKind,
        message: &str,
        target: Option<&Path>,
    ) -> ClassifiedFinding {
        let file = relative_slash_path(self.root, file);
        ClassifiedFinding {
            kind,
            finding: RuleFinding {
                rule: RULE_ID.to_owned(),
                message: format!("{file}: {message}"),
                file,
                line,
                import: None,
                target: target.map(|target| relative_slash_path(self.root, target)),
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
            },
        }
    }
}
