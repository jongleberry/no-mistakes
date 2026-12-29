//! The lookup surface a helper machine uses for other callees and constants.

use super::super::CallArg;
use super::Callee;
use crate::embedded::helpers::SiteArg;
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;

/// Looks helpers up in the module being executed (and beyond, for imports).
pub trait Callees {
    /// `strict` is the caller's strictness.
    fn call(&mut self, name: &str, args: &[SiteArg], strict: bool) -> Callee;

    /// Whether the callee is imported from an external, non-tag package.
    fn external_scalar(&mut self, _name: &str) -> bool {
        false
    }

    /// Whether `name` is a scalar constant of the module, such as an imported
    /// number or text. A proven scalar binds, and so does a name the module
    /// cannot resolve, the reading a helper template always had. A fragment
    /// constant binds through [`Self::constant_fragment`] when its SQL is
    /// complete and otherwise stays unbound. The default keeps every free
    /// name unbound.
    fn scalar_constant(&mut self, _name: &str) -> bool {
        false
    }

    /// Whether `name.member` selects a scalar constant through a namespace
    /// import. The default keeps every member unbound.
    fn scalar_member_constant(&mut self, _name: &str, _member: &str) -> bool {
        false
    }

    /// Complete SQL text of an exported fragment constant, or of its
    /// namespace member. `None` keeps the read unbound: the constant may not
    /// be a fragment, or its fragment text may be incomplete.
    fn constant_fragment(&mut self, _name: &str, _member: Option<&str>) -> Option<RecoveredSql> {
        None
    }

    /// Whether the helper is known to append to no builder for these call-site
    /// arguments (`Program::keeps_builders_with`).
    fn keeps_builders(&mut self, name: &str, args: &[CallArg]) -> bool;
}
