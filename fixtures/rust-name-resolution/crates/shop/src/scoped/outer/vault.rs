// The private glob imports `clamp` for this module only.
use crate::limits::*;

mod keys;

pub(in crate::scoped::outer) use self::keys::Shared;
pub(super) use keys::Parent;

pub fn fee(_: super::super::outer::tools::Rate) -> u64 {
    clamp(STEP)
}
