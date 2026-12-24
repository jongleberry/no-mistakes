//! Instance fields that hold a pool, such as `this.pool` or `this.#pool`.
//!
//! A field that starts as a module pool is that pool. Any other pool field is its own
//! pool, known only inside the instance: `other.pool` is a different one.

use super::holds::ResolvedCheckout;
use super::model::{ArgExpr, CallSite, ClassField, FileId, PoolId};
use super::pool_ctor::resolves_to_pool_ctor;
use super::pools::{ExprResolution, PoolResolver};
use super::typed_pools::names_pool;
use rustc_hash::FxHashMap;

/// A class, by its offset, and the name of one of its fields.
type FieldKey<'a> = (u32, &'a str);

/// What the class says about one field, with the position of each entry in the file.
type Evidence<'a> = Vec<(usize, &'a ClassField)>;

#[derive(Default)]
pub(super) struct FieldPools<'a> {
    pub(super) by_name: FxHashMap<(FileId, u32, &'a str), PoolId>,
    /// Pools that only the class knows, with the field that names each.
    own: FxHashMap<PoolId, FieldKey<'a>>,
}

pub(super) fn build<'a>(resolver: &PoolResolver<'a>) -> FieldPools<'a> {
    let mut fields = FieldPools::default();
    let project = resolver.project;
    for (idx, file) in project.files.iter().enumerate() {
        let file_id = FileId(idx as u32);
        let mut evidence: Vec<(FieldKey<'a>, Evidence<'a>)> = Vec::new();
        let mut index = FxHashMap::default();
        for (ordinal, field) in file.class_fields.iter().enumerate() {
            let key = (field.class, field.name.as_str());
            let at = *index.entry(key).or_insert_with(|| {
                evidence.push((key, Vec::new()));
                evidence.len() - 1
            });
            evidence[at].1.push((ordinal, field));
        }
        for (key, entries) in evidence {
            let shared = entries.iter().find_map(|(_, field)| {
                match resolver.resolve_expr(file_id, None, field.value.as_ref()?) {
                    ExprResolution::Pool(pool) => Some(pool),
                    ExprResolution::Param(_) | ExprResolution::Other => None,
                }
            });
            let constructed = || {
                entries.iter().find_map(|(_, field)| {
                    let c = field.construct.as_ref()?;
                    resolves_to_pool_ctor(
                        project,
                        resolver.options,
                        file_id,
                        &c.specifier,
                        &c.export_path,
                        c.target_file,
                    )
                    .then_some(PoolId {
                        file: file_id,
                        construct_offset: c.offset,
                    })
                })
            };
            let typed = || {
                entries.iter().find_map(|(ordinal, field)| {
                    let type_name = field.type_name.as_deref()?;
                    // Counted down below the typed parameters of the file.
                    let offset = u32::MAX - (file.typed_parameters.len() + ordinal) as u32;
                    names_pool(project, resolver.options, file_id, type_name).then_some(PoolId {
                        file: file_id,
                        construct_offset: offset,
                    })
                })
            };
            let pool = shared.or_else(|| {
                let own = constructed().or_else(typed)?;
                fields.own.insert(own, key);
                Some(own)
            });
            if let Some(pool) = pool {
                fields.by_name.insert((file_id, key.0, key.1), pool);
            }
        }
    }
    fields
}

impl PoolResolver<'_> {
    pub(super) fn is_field_pool(&self, pool: PoolId) -> bool {
        self.fields.own.contains_key(&pool)
    }

    /// Whether `caller` assigns the field of `pool` in `from..to`, so that the field may
    /// no longer name the pool that was held.
    pub(super) fn field_written(
        &self,
        file_id: FileId,
        caller: Option<u32>,
        pool: PoolId,
        (from, to): (u32, u32),
    ) -> bool {
        self.fields.own.get(&pool).is_some_and(|&(class, name)| {
            self.project.file(file_id).field_writes.iter().any(|write| {
                Some(write.owner) == caller
                    && write.class == class
                    && write.name == name
                    && (from..to).contains(&write.offset)
            })
        })
    }

    /// The held pools that `site` can still reach through its own fields.
    pub(super) fn unwritten(
        &self,
        file_id: FileId,
        site: &CallSite,
        mut held: Vec<PoolId>,
        checkouts: &[ResolvedCheckout],
    ) -> Vec<PoolId> {
        // A callback hold starts where the callback does.
        let from = checkouts
            .iter()
            .filter(|c| c.owner == site.caller_id)
            .filter(|c| (c.hold_start..c.hold_end).contains(&site.offset))
            .map(|c| c.hold_start)
            .min()
            .unwrap_or(0);
        held.retain(|&pool| {
            !self.field_written(file_id, site.caller_id, pool, (from, site.offset))
        });
        held
    }
}

/// Whether `site` calls a member of something other than `this`, so that a field
/// that the callee queries belongs to another instance.
pub(super) fn other_instance(site: &CallSite) -> bool {
    matches!(site.callee_expr, ArgExpr::Member(..))
        && !site
            .source_callee
            .split_once('.')
            .is_some_and(|(object, rest)| matches!(object, "this" | "super") && !rest.contains('.'))
}
