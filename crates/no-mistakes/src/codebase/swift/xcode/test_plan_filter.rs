use super::types::SwiftXcodeDiagnostic;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum TestPlanFilterEntry {
    Class(String),
    Method {
        class: String,
        base_name: String,
        params: Option<String>,
    },
    TopLevelFunction {
        base_name: String,
        params: Option<String>,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct XcodeTargetTestFilter {
    /// Source `.xctestplan` path for diagnostics when an entry cannot be matched.
    pub plan_path: PathBuf,
    /// `None` when `selectedTests` is absent (automatic inclusion) or had an unparseable/unmatched entry.
    pub selected: Option<BTreeSet<TestPlanFilterEntry>>,
    pub skipped: BTreeSet<TestPlanFilterEntry>,
}

impl XcodeTargetTestFilter {
    pub(crate) fn is_empty_selection(&self) -> bool {
        self.selected.as_ref().is_some_and(BTreeSet::is_empty)
    }

    pub(crate) fn is_active(&self) -> bool {
        self.selected.is_some() || !self.skipped.is_empty()
    }

    pub(crate) fn merge_with(&mut self, other: Self) {
        self.selected = match (self.selected.take(), other.selected) {
            (None, _) | (_, None) => None,
            (Some(mut a), Some(b)) => {
                a.extend(b);
                Some(a)
            }
        };
        if !self.skipped.is_empty() {
            self.skipped.retain(|entry| other.skipped.contains(entry));
        }
    }

    pub(super) fn allows_top_level(&self, name: &str, params: Option<&str>) -> bool {
        let entry = TestPlanFilterEntry::TopLevelFunction {
            base_name: name.to_owned(),
            params: params.map(str::to_owned),
        };
        let selected_ok = self
            .selected
            .as_ref()
            .is_none_or(|set| set.contains(&entry));
        selected_ok && !self.skipped.contains(&entry)
    }

    pub(super) fn allows_method(&self, class: &str, name: &str, params: Option<&str>) -> bool {
        let method = TestPlanFilterEntry::Method {
            class: class.to_owned(),
            base_name: name.to_owned(),
            params: params.map(str::to_owned),
        };
        let selected_ok = self.selected.as_ref().is_none_or(|set| {
            set.contains(&TestPlanFilterEntry::Class(class.to_owned())) || set.contains(&method)
        });
        selected_ok && !self.skipped.contains(&method)
    }
}

pub(super) fn parse_target_filter(
    plan_path: &Path,
    target_name: &str,
    raw_selected: Option<&[String]>,
    raw_skipped: &[String],
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) -> XcodeTargetTestFilter {
    let selected = raw_selected.and_then(|list| {
        let mut parsed = BTreeSet::new();
        let mut invalid = false;
        for raw in list {
            match parse_filter_entry(raw) {
                Some(entry) => {
                    parsed.insert(entry);
                }
                None => {
                    invalid = true;
                    diagnostics.push(SwiftXcodeDiagnostic {
                        path: plan_path.to_path_buf(),
                        message: format!(
                            "Unsupported `.xctestplan` `selectedTests` entry `{raw}` for target `{target_name}`; keeping tests selected"
                        ),
                    });
                }
            }
        }
        (!invalid).then_some(parsed)
    });

    let mut skipped = BTreeSet::new();
    for raw in raw_skipped {
        match parse_filter_entry(raw) {
            Some(entry) => {
                skipped.insert(entry);
            }
            None => {
                diagnostics.push(SwiftXcodeDiagnostic {
                    path: plan_path.to_path_buf(),
                    message: format!(
                        "Unsupported `.xctestplan` `skippedTests` entry `{raw}` for target `{target_name}`; keeping tests selected"
                    ),
                });
            }
        }
    }

    XcodeTargetTestFilter {
        plan_path: plan_path.to_path_buf(),
        selected,
        skipped,
    }
}

pub(super) fn parse_filter_entry(raw: &str) -> Option<TestPlanFilterEntry> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<&str> = trimmed.split('/').collect();
    match parts.as_slice() {
        [single] => {
            if let Some((base, params)) = split_call_signature(single) {
                Some(TestPlanFilterEntry::TopLevelFunction {
                    base_name: base,
                    params,
                })
            } else if is_swift_ident(single) {
                Some(TestPlanFilterEntry::Class((*single).to_owned()))
            } else {
                None
            }
        }
        [class, method] => {
            if !is_swift_ident(class) {
                return None;
            }
            let (base_name, params) = if method.contains('(') {
                split_call_signature(method)?
            } else if is_swift_ident(method) {
                ((*method).to_owned(), None)
            } else {
                return None;
            };
            Some(TestPlanFilterEntry::Method {
                class: (*class).to_owned(),
                base_name,
                params,
            })
        }
        _ => None,
    }
}

fn split_call_signature(raw: &str) -> Option<(String, Option<String>)> {
    let (name, rest) = raw.split_once('(')?;
    let inner = rest.strip_suffix(')')?;
    if !is_swift_ident(name) || inner.contains('(') || inner.contains(')') {
        return None;
    }
    if inner.is_empty() {
        return Some((name.to_owned(), None));
    }
    let labels = inner.strip_suffix(':')?;
    if labels
        .split(':')
        .all(|label| label == "_" || is_swift_ident(label))
    {
        Some((name.to_owned(), Some(inner.to_owned())))
    } else {
        None
    }
}

fn is_swift_ident(value: &str) -> bool {
    !value.is_empty() && value.chars().all(|c| c.is_alphanumeric() || c == '_')
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "test_plan_filter_tests.rs"]
mod tests;
