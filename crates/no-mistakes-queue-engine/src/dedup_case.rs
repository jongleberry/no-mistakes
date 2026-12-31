use crate::extract_visitor::QueueVisitor;
use crate::facts::FileFacts;
use oxc_ast::ast::SwitchStatement;
use std::ops::RangeInclusive;
use std::sync::Arc;

#[derive(Debug)]
enum Label {
    Literal(String),
    Imported(String),
    Unknown,
    Default,
}

/// The labels of one job-name switch are shared by every enqueue in its arms.
#[derive(Debug, Clone)]
pub struct DedupCase {
    labels: Arc<[Label]>,
    reaching: RangeInclusive<usize>,
}

impl DedupCase {
    pub(crate) fn new(visitor: &QueueVisitor<'_>, stmt: &SwitchStatement<'_>) -> Self {
        let labels = stmt
            .cases
            .iter()
            .map(|case| {
                let Some(test) = &case.test else {
                    return Label::Default;
                };
                match crate::extract_processor::dispatch_value(visitor, test, false) {
                    (Some(name), _) => Label::Literal(name),
                    (_, Some(local)) => Label::Imported(local),
                    _ => Label::Unknown,
                }
            })
            .collect();
        Self {
            labels,
            reaching: 0..=0,
        }
    }

    pub(crate) fn arm(&self, reaching: RangeInclusive<usize>) -> Self {
        Self {
            labels: self.labels.clone(),
            reaching,
        }
    }

    /// A switch enters at the first matching label, or at default if none match.
    /// Unknown labels matter only if they could change whether this body runs.
    pub(crate) fn matches(&self, job: &str, file: Option<&FileFacts>) -> Option<bool> {
        let mut fallback = false;
        let mut uncertain = None;
        for (index, label) in self.labels.iter().enumerate() {
            let reaches = self.reaching.contains(&index);
            let name = match label {
                Label::Literal(value) => Some(value),
                Label::Imported(local) => file
                    .and_then(|f| f.resolved_job_imports.get(local))
                    .and_then(Option::as_ref),
                Label::Unknown => None,
                Label::Default => {
                    fallback = reaches;
                    continue;
                }
            };
            match name {
                Some(value) if value == job => {
                    fallback = reaches;
                    break;
                }
                Some(_) => {}
                None if uncertain.is_some_and(|prior| prior != reaches) => return None,
                None => uncertain = Some(reaches),
            }
        }
        uncertain
            .is_none_or(|reaches| reaches == fallback)
            .then_some(fallback)
    }
}
