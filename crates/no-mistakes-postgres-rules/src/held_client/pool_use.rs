//! A pool that a function queries, and what a caller of that function knows it as.
//!
//! A pool read from a field belongs to the moment and the instance of the read. The same
//! field can hold something else in the caller, and `other.count()` reads another one.

use super::model::{ArgExpr, CallSite, CallableKey, FileId, PoolId};
use super::pools::PoolResolver;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct PoolUse {
    pub(super) pool: PoolId,
    /// The field that named the pool, and where it was read.
    read: Option<(u32, u32)>,
}

impl From<PoolId> for PoolUse {
    fn from(pool: PoolId) -> Self {
        Self { pool, read: None }
    }
}

/// How a function comes to run another one.
#[derive(Clone, Copy)]
pub(super) struct Reach {
    /// The file of the function that runs the callee.
    pub(super) file: FileId,
    pub(super) callee: CallableKey,
    /// Where it runs in the caller.
    pub(super) at: u32,
    /// The callee runs on an instance that is not `this` of the caller.
    pub(super) other_instance: bool,
}

impl Reach {
    pub(super) fn call(file: FileId, callee: CallableKey, site: &CallSite) -> Self {
        Self {
            file,
            callee,
            at: site.offset,
            other_instance: other_instance(site),
        }
    }

    /// A callback runs where its mapper does, and shares `this` with the caller.
    pub(super) fn callback(
        file: FileId,
        callee: CallableKey,
        site: &CallSite,
        mapper: Option<&CallSite>,
    ) -> Self {
        Self {
            file,
            callee,
            at: mapper.unwrap_or(site).offset,
            other_instance: false,
        }
    }
}

impl PoolResolver<'_> {
    /// The use of `pool`, which `expr` resolved to.
    pub(super) fn pool_use(&self, file: FileId, expr: &ArgExpr, pool: PoolId) -> PoolUse {
        let read = match expr {
            ArgExpr::Field { class, name, at } => {
                self.fields.name(file, *class, name).map(|name| (name, *at))
            }
            _ => None,
        };
        PoolUse { pool, read }
    }

    /// What the caller knows `used` as, or `None` when it cannot hold that pool.
    pub(super) fn reached(&self, reach: Reach, used: PoolUse) -> Option<PoolUse> {
        let Some((name, at)) = used.read else {
            return Some(used);
        };
        let Reach { callee, .. } = reach;
        // A `const` outside the callee took the pool before the callee ran.
        if at < callee.callable_id {
            return Some(used);
        }
        // The callee put this value in the field itself.
        if self
            .fields
            .written(callee.file, name, at)
            .is_some_and(|value| value.construct_offset > callee.callable_id)
        {
            return None;
        }
        if reach.other_instance {
            return (!self.fields.is_own(used.pool)).then(|| used.pool.into());
        }
        let now = self.fields.written(reach.file, name, reach.at);
        Some(PoolUse {
            pool: now.unwrap_or(used.pool),
            read: Some((name, reach.at)),
        })
    }
}

/// Whether `site` calls a member of something other than `this`, so that a field
/// that the callee queries belongs to another instance.
fn other_instance(site: &CallSite) -> bool {
    matches!(site.callee_expr, ArgExpr::Member(..))
        && !site
            .source_callee
            .split_once('.')
            .is_some_and(|(object, rest)| matches!(object, "this" | "super") && !rest.contains('.'))
}
