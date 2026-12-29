//! A SQL fragment handed to a helper as a value.

use super::{ImportedSite, SiteArg};
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use std::hash::{Hash, Hasher};

/// A fragment whose whole text is known where the helper is called.
///
/// The caller may still hold the same mutable builder, so a helper may copy the
/// text but never append to the fragment or hand it back.
#[derive(Debug, Eq)]
#[cfg_attr(not(test), derive(Clone))]
pub struct FragmentArg(pub Box<RecoveredSql>);

/// Unlike [`RecoveredSql`], two call sites of one text stay distinct: helper
/// results are memoized by argument and carry the invocations they were given.
impl PartialEq for FragmentArg {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0 && self.0.invocations == other.0.invocations
    }
}

impl Hash for FragmentArg {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.sql.hash(state);
        self.0.line.hash(state);
    }
}

impl SiteArg {
    /// Whether the value is a [`SiteArg::Fragment`] or holds one.
    pub fn holds_fragment(&self) -> bool {
        self.any_leaf(|arg| matches!(arg, Self::Fragment(_)))
    }
}

impl SiteArg {
    /// Whether the value is or holds a conditional arm choice.
    pub fn holds_choice(&self) -> bool {
        self.any_leaf(|arg| matches!(arg, Self::Choice(_)))
    }

    pub fn holds_imported(&self) -> bool {
        self.any_leaf(|arg| {
            matches!(
                arg,
                Self::AfterRead(_)
                    | Self::CallResults(_)
                    | Self::WrittenImports(_)
                    | Self::Imported(_)
                    | Self::ImportedCall(_)
            )
        })
    }

    /// Whether the value is or holds one that may be or hold a builder: the
    /// fixed shape of a helper summary would bind it as a plain value.
    pub fn holds_hidden(&self) -> bool {
        self.any_leaf(|arg| matches!(arg, Self::Hidden | Self::Spread))
    }
}

impl ImportedSite {
    /// The fragment literal whose text the walk wrote before the call's hole.
    ///
    /// The helper may return that same builder, as with [`SiteArg::Builder`], or
    /// copy its text into other SQL. Only running the helper tells which.
    pub fn base(&self) -> Option<(usize, &RecoveredSql)> {
        let mut fragments = self
            .args
            .iter()
            .enumerate()
            .filter_map(|(index, arg)| match arg {
                SiteArg::Fragment(fragment) => Some((index, &*fragment.0)),
                _ => None,
            });
        let base = fragments.next()?;
        (fragments.next().is_none() && !self.args.contains(&SiteArg::Builder)).then_some(base)
    }
}

#[cfg(test)]
mod tests;
