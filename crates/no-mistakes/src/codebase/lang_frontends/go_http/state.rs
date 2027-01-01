use super::env::{ReturnedKind, RouterCallRef, RouterState};
use crate::codebase::lang_frontends::http_evidence::join_route_prefix;

impl RouterState {
    pub(super) fn is_router(&self) -> bool {
        match self.concrete() {
            Self::Multi(items) => items.iter().any(Self::is_router),
            Self::Prefix(_)
            | Self::PartialGroup(_)
            | Self::UnknownParameter
            | Self::Tainted(_)
            | Self::Returned(_, ReturnedKind::Known(_) | ReturnedKind::UnknownFramework) => true,
            _ => false,
        }
    }

    pub(super) fn is_net_http_router(&self) -> bool {
        match self.concrete() {
            Self::Multi(items) => items.iter().any(Self::is_net_http_router),
            Self::Returned(_, ReturnedKind::UnknownNetHttp) => true,
            _ => self.is_router(),
        }
    }

    // An empty path on a parameter only identifies a route once the caller
    // supplies the group. Keep it in the summary until linking.
    pub(super) fn pending_root(&self) -> bool {
        self.slot().is_some() && matches!(self.concrete(), Self::PartialGroup(_))
    }

    pub(super) fn nested(self, segment: &str) -> Self {
        match self {
            Self::Prefix(base) | Self::Returned(_, ReturnedKind::Known(base)) => {
                Self::Prefix(join_route_prefix(&base, segment))
            }
            Self::PartialGroup(base) => Self::PartialGroup(join_route_prefix(&base, segment)),
            Self::Parameter(i, base) => Self::Parameter(i, Box::new(base.nested(segment))),
            Self::Multi(items) => {
                Self::Multi(items.into_iter().map(|s| s.nested(segment)).collect())
            }
            Self::UnknownParameter => Self::UnknownParameter,
            Self::Tainted(base) => Self::Tainted(join_route_prefix(&base, segment)),
            Self::Returned(_, ReturnedKind::UnknownFramework | ReturnedKind::UnknownNetHttp) => {
                Self::Tainted(join_route_prefix("", segment))
            }
            _ => Self::Tainted(String::new()),
        }
    }

    pub(super) fn slot(&self) -> Option<usize> {
        match self {
            Self::Parameter(i, _) => Some(*i),
            _ => None,
        }
    }

    pub(super) fn concrete(&self) -> &Self {
        if let Self::Parameter(_, base) = self {
            base
        } else {
            self
        }
    }

    pub(super) fn prefix(&self) -> Option<&str> {
        match self.concrete() {
            Self::Prefix(p) | Self::PartialGroup(p) | Self::Returned(_, ReturnedKind::Known(p)) => {
                Some(p)
            }
            Self::UnknownParameter => Some(""),
            _ => None,
        }
    }

    pub(super) fn tainted_suffix(&self) -> Option<&str> {
        match self.concrete() {
            Self::Tainted(s) => Some(s),
            Self::Returned(_, ReturnedKind::UnknownFramework) => Some(""),
            _ => None,
        }
    }

    pub(super) fn net_http_tainted_suffix(&self) -> Option<&str> {
        self.tainted_suffix().or_else(|| {
            matches!(
                self.concrete(),
                Self::Returned(_, ReturnedKind::UnknownNetHttp)
            )
            .then_some("")
        })
    }

    pub(super) fn call_ref(&self) -> Option<&RouterCallRef> {
        match self.concrete() {
            Self::Returned(r, _) => Some(r),
            _ => None,
        }
    }

    pub(super) fn branches(&self) -> Vec<Self> {
        match self {
            Self::Multi(items) => items.clone(),
            other => vec![other.clone()],
        }
    }

    pub(super) fn combine(self, other: Self) -> Self {
        let mut items = self.branches();
        for branch in other.branches() {
            if !items.contains(&branch) {
                items.push(branch);
            }
        }
        Self::Multi(items)
    }
}
