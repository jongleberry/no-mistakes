use crate::extract_helpers::static_string;
use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;

#[derive(Clone, Default)]
pub(super) enum Member<'node, 'ast> {
    #[default]
    Absent,
    Unknown,
    Possible(Vec<&'node Expression<'ast>>),
    Value(&'node Expression<'ast>),
}

impl<'node, 'ast> Member<'node, 'ast> {
    fn values(&self) -> &[&'node Expression<'ast>] {
        match self {
            Self::Value(value) => std::slice::from_ref(value),
            Self::Possible(values) => values,
            Self::Absent | Self::Unknown => &[],
        }
    }

    fn overlay<const KEEP: bool>(&mut self, next: Self) {
        match next {
            Self::Absent => {}
            Self::Unknown if KEEP && !self.values().is_empty() => {
                if let Self::Value(value) = self {
                    *self = Self::Possible(vec![*value]);
                }
            }
            Self::Possible(mut values) if KEEP => {
                // A changed spread may have lost the property. Keep earlier
                // alternatives and deduplicate shared spread paths by AST site.
                values.extend_from_slice(self.values());
                let mut seen = FxHashSet::default();
                values.retain(|value| seen.insert(value.span().start));
                *self = Self::Possible(values);
            }
            _ => *self = next,
        }
    }

    fn conditional<const KEEP: bool>(left: Self, right: Self) -> Self {
        if matches!((&left, &right), (Self::Absent, Self::Absent)) {
            Self::Absent
        } else if KEEP {
            // Both arms are optional. Reuse spread deduplication for shared declarations.
            let mut result = Self::Unknown;
            for arm in [left, right] {
                if !arm.values().is_empty() {
                    result.overlay::<true>(Self::Possible(arm.values().to_vec()));
                }
            }
            result
        } else {
            Self::Unknown
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct FlowMembers<'node, 'ast> {
    pub(super) queue_name: Member<'node, 'ast>,
    pub(super) job: Member<'node, 'ast>,
    pub(super) children: Member<'node, 'ast>,
}

impl<'node, 'ast> FlowMembers<'node, 'ast> {
    pub(super) const UNKNOWN: Self = Self {
        queue_name: Member::Unknown,
        job: Member::Unknown,
        children: Member::Unknown,
    };

    pub(super) fn conditional<const KEEP: bool>(left: Self, right: Self) -> Self {
        Self {
            queue_name: Member::conditional::<KEEP>(left.queue_name, right.queue_name),
            job: Member::conditional::<KEEP>(left.job, right.job),
            children: Member::conditional::<KEEP>(left.children, right.children),
        }
    }

    pub(crate) fn queue_name(&self) -> Option<String> {
        self.queue_exprs().first().and_then(|v| static_string(v))
    }

    pub(crate) fn job(&self) -> Option<String> {
        self.job_exprs().first().and_then(|v| static_string(v))
    }

    pub(crate) fn uncertain_identity(&self) -> bool {
        matches!(self.queue_name, Member::Possible(_)) || self.possible_job()
    }

    pub(crate) fn possible_job(&self) -> bool {
        matches!(self.job, Member::Possible(_))
    }

    pub(crate) fn unknown_children(&self) -> bool {
        matches!(self.children, Member::Possible(_) | Member::Unknown)
    }

    pub(crate) fn queue_exprs(&self) -> &[&'node Expression<'ast>] {
        self.queue_name.values()
    }

    pub(crate) fn job_exprs(&self) -> &[&'node Expression<'ast>] {
        self.job.values()
    }

    pub(crate) fn child_exprs(&self) -> &[&'node Expression<'ast>] {
        self.children.values()
    }

    pub(super) fn overlay<const KEEP: bool>(&mut self, next: Self) {
        self.queue_name.overlay::<KEEP>(next.queue_name);
        self.job.overlay::<KEEP>(next.job);
        self.children.overlay::<KEEP>(next.children);
    }
}
