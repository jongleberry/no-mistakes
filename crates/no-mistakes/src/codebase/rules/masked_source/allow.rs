use super::super::{
    allow_audit::{AllowAudit, CheckedScope},
    path_filter::GlobMatcher,
    RuleFinding,
};
use crate::codebase::ts_source::SourceStore;
use std::path::Path;

pub(crate) struct FileAllow {
    patterns: Vec<String>,
    matchers: Vec<GlobMatcher>,
    audit: Option<AllowAudit>,
    checked: dashmap::DashSet<std::path::PathBuf>,
}

impl FileAllow {
    pub(crate) fn new(patterns: &[String], context: &str) -> anyhow::Result<Self> {
        Ok(Self {
            patterns: patterns.to_vec(),
            matchers: patterns
                .iter()
                .map(|pattern| GlobMatcher::new(std::slice::from_ref(pattern), context))
                .collect::<anyhow::Result<_>>()?,
            audit: None,
            checked: dashmap::DashSet::new(),
        })
    }

    pub(crate) fn setup(
        &mut self,
        root: &Path,
        config: &crate::config::v2::NoMistakesConfig,
        rule: &crate::config::v2::schema::RuleDef,
        sources: &SourceStore,
    ) {
        if self.patterns.is_empty() {
            return;
        }
        self.audit = Some(AllowAudit::new_files(
            root,
            config,
            rule,
            Some(sources),
            "allow",
            self.patterns.len(),
        ));
    }

    pub(crate) fn is_match(&self, rel: &str) -> bool {
        self.matchers.iter().any(|matcher| matcher.is_match(rel))
    }

    pub(crate) fn suppress(&self, rel: &str, has_finding: bool) -> bool {
        if has_finding {
            if let Some(audit) = &self.audit {
                return audit
                    .usage
                    .suppress(self.matchers.iter().map(|matcher| matcher.is_match(rel)));
            }
        }
        self.is_match(rel)
    }

    pub(crate) fn checked(&self, path: &Path) {
        if self.audit.is_some() {
            self.checked.insert(path.to_path_buf());
        }
    }

    pub(crate) fn audits_missing_files(&self) -> bool {
        self.audit
            .as_ref()
            .is_some_and(AllowAudit::audits_missing_files)
    }

    pub(crate) fn finish_missing_selected(
        &self,
        selected: impl Fn(&str) -> bool,
    ) -> Vec<RuleFinding> {
        self.audit.as_ref().map_or_else(Vec::new, |audit| {
            audit.finish_files(
                |_| false,
                |index| {
                    if selected(&self.patterns[index]) {
                        self.patterns[index].clone()
                    } else {
                        String::new()
                    }
                },
                |index| self.patterns[index].clone(),
            )
        })
    }

    pub(crate) fn finish(&self, root: &Path, sources: &SourceStore) -> Vec<RuleFinding> {
        self.finish_selected(root, sources, |_| true)
    }

    pub(crate) fn finish_selected(
        &self,
        root: &Path,
        sources: &SourceStore,
        selected: impl Fn(&str) -> bool,
    ) -> Vec<RuleFinding> {
        let Some(audit) = &self.audit else {
            return Vec::new();
        };
        let checked: Vec<_> = self.checked.iter().map(|path| path.key().clone()).collect();
        let scope = CheckedScope::new(root, Some(sources), &checked);
        audit.finish_files(
            |index| scope.glob(&self.patterns[index]),
            |index| {
                if selected(&self.patterns[index]) {
                    self.patterns[index].clone()
                } else {
                    String::new()
                }
            },
            |index| self.patterns[index].clone(),
        )
    }
}
