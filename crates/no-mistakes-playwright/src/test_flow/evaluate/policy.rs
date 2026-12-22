use crate::test_flow::Statement;
use regex::Regex;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct DisallowedTargetPattern {
    pub source: String,
    pub regex: Regex,
}

#[derive(Clone, Debug, Default)]
pub struct FlowPolicy {
    pub max_navigations_per_test: Option<usize>,
    pub disallowed_navigation_targets: Vec<DisallowedTargetPattern>,
}

impl FlowPolicy {
    pub fn is_default(&self) -> bool {
        self.max_navigations_per_test.is_none() && self.disallowed_navigation_targets.is_empty()
    }

    pub fn merge_from(&mut self, other: &Self) {
        self.max_navigations_per_test = match (
            self.max_navigations_per_test,
            other.max_navigations_per_test,
        ) {
            (Some(left), Some(right)) => Some(left.min(right)),
            (left, right) => left.or(right),
        };
        for pattern in &other.disallowed_navigation_targets {
            if !self
                .disallowed_navigation_targets
                .iter()
                .any(|existing| existing.source == pattern.source)
            {
                self.disallowed_navigation_targets.push(pattern.clone());
            }
        }
    }

    pub(super) fn match_disallowed_target(&self, target: &str) -> Option<&str> {
        self.disallowed_navigation_targets
            .iter()
            .find(|pattern| pattern.regex.is_match(target))
            .map(|pattern| pattern.source.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NavCount {
    Exact(usize),
    Unbounded,
}

impl Default for NavCount {
    fn default() -> Self {
        Self::Exact(0)
    }
}

impl NavCount {
    pub(super) fn increment(&mut self) {
        *self = match *self {
            Self::Exact(count) => Self::Exact(count.saturating_add(1)),
            Self::Unbounded => Self::Unbounded,
        };
    }

    pub(super) fn add(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(left), Self::Exact(right)) => Self::Exact(left.saturating_add(right)),
            _ => Self::Unbounded,
        }
    }

    pub(super) fn max(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(left), Self::Exact(right)) => Self::Exact(left.max(right)),
            _ => Self::Unbounded,
        }
    }

    pub(super) fn repeat_loop(self) -> Self {
        match self {
            Self::Exact(0) => Self::Exact(0),
            _ => Self::Unbounded,
        }
    }

    pub(super) fn exceeds(self, limit: usize) -> bool {
        match self {
            Self::Exact(count) => count > limit,
            Self::Unbounded => true,
        }
    }
}

pub(super) struct DisallowedTarget {
    pub line: u32,
    pub target: Arc<str>,
    pub pattern: String,
}

pub(super) fn contains_control_flow(statements: &[Statement]) -> bool {
    statements.iter().any(|statement| match statement {
        Statement::If { .. } | Statement::Loop { .. } => true,
        Statement::Bind(..)
        | Statement::Call(..)
        | Statement::Return(..)
        | Statement::ReturnVoid => false,
    })
}
