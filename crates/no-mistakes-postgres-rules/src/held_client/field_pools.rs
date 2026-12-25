//! Instance fields that hold a pool, such as `this.pool` or `this.#pool`.
//!
//! A field that starts as a module pool, and that nothing writes later, is that pool. Any
//! other pool field is its own pool, known only inside the instance: `other.pool` is a
//! different one. After a write, the field names what that write put there.

use super::model::{ArgExpr, ClassField, FileId, FileProjection, PoolId};
use super::pool_ctor::resolves_to_pool_ctor;
use super::pools::{ExprResolution, PoolResolver};
use super::typed_pools::names_pool;
use rustc_hash::{FxHashMap, FxHashSet};

/// A field name, so that a read is cheap to copy.
type NameId = u32;

/// What the class says about one field, with the position of each entry in the file.
type Evidence<'a> = Vec<(usize, &'a ClassField)>;

/// A pool, and whether only the instance knows it.
type Found = Option<(PoolId, bool)>;

#[derive(Default)]
pub(super) struct FieldPools<'a> {
    by_name: FxHashMap<(FileId, u32, &'a str), (PoolId, NameId)>,
    /// Pools that only one instance knows, and the values that writes put in a field.
    own: FxHashSet<PoolId>,
    /// Where each write of a field starts and ends to count, in source order.
    writes: FxHashMap<(FileId, NameId), Vec<(u32, u32)>>,
}

impl FieldPools<'_> {
    /// What the last write before `at` in the same method put in the field. A write counts
    /// until its method ends, so the name alone also finds the writes of a subclass.
    pub(super) fn written(&self, file: FileId, name: NameId, at: u32) -> Option<PoolId> {
        let writes = self.writes.get(&(file, name))?;
        let before = writes.partition_point(|&(offset, _)| offset <= at);
        let mut earlier = writes[..before].iter().rev();
        let (offset, _) = earlier.find(|&&(_, until)| at < until)?;
        Some(starting_at(file, *offset))
    }

    pub(super) fn name(&self, file: FileId, class: u32, name: &str) -> Option<NameId> {
        Some(self.by_name.get(&(file, class, name))?.1)
    }

    /// The pool that `this.name` holds at `at`.
    pub(super) fn read(&self, file: FileId, class: u32, name: &str, at: u32) -> Option<PoolId> {
        let &(pool, name) = self.by_name.get(&(file, class, name))?;
        Some(self.written(file, name, at).unwrap_or(pool))
    }

    pub(super) fn is_own(&self, pool: PoolId) -> bool {
        self.own.contains(&pool)
    }
}

/// A write is known by its end, where no `new Pool()` and no factory call can start.
fn starting_at(file: FileId, offset: u32) -> PoolId {
    PoolId {
        file,
        construct_offset: offset,
    }
}

/// The identity of a field without a `new Pool()` of its own, counted down below the
/// typed parameters of the file.
fn declared(file: &FileProjection, id: FileId, ordinal: usize) -> PoolId {
    starting_at(
        id,
        u32::MAX - (file.typed_parameters.len() + ordinal) as u32,
    )
}

pub(super) fn build<'a>(resolver: &PoolResolver<'a>) -> FieldPools<'a> {
    let mut fields = FieldPools::default();
    let mut names: FxHashMap<&'a str, NameId> = FxHashMap::default();
    let files = || {
        resolver
            .project
            .files
            .iter()
            .zip(0..)
            .map(|(file, id)| (FileId(id), file))
    };
    for (id, file) in files() {
        let written: FxHashSet<(u32, &str)> = file
            .field_writes
            .iter()
            .map(|write| (write.class, write.name.as_str()))
            .collect();
        let mut evidence: FxHashMap<(u32, &'a str), Evidence<'a>> = FxHashMap::default();
        for (ordinal, field) in file.class_fields.iter().enumerate() {
            let entries = evidence.entry((field.class, &field.name)).or_default();
            entries.push((ordinal, field));
        }
        for (key, entries) in evidence {
            let found = started(resolver, id, &entries, written.contains(&key))
                .or_else(|| constructed(resolver, id, &entries))
                .or_else(|| typed(resolver, id, &entries));
            let Some((pool, own)) = found else {
                continue;
            };
            let next = names.len() as NameId;
            let name = *names.entry(key.1).or_insert(next);
            fields.by_name.insert((id, key.0, key.1), (pool, name));
            if own {
                fields.own.insert(pool);
            }
        }
    }
    for (id, file) in files() {
        for write in &file.field_writes {
            if let Some(&name) = names.get(write.name.as_str()) {
                fields.own.insert(starting_at(id, write.offset));
                let writes = fields.writes.entry((id, name)).or_default();
                writes.push((write.offset, write.until));
            }
        }
    }
    for writes in fields.writes.values_mut() {
        writes.sort_unstable();
    }
    fields
}

/// The pool of the value that the field starts with: a module pool, or a factory's.
fn started(
    resolver: &PoolResolver<'_>,
    file: FileId,
    entries: &Evidence<'_>,
    written: bool,
) -> Found {
    let mut start: Option<(PoolId, usize)> = None;
    // A field that something writes, or that starts with two values, may no longer hold
    // the module pool. It still holds one pool, so it gets an identity of its own.
    let mut shared = !written;
    for (ordinal, field) in entries {
        let Some(value) = &field.value else {
            continue;
        };
        match (resolver.resolve_expr(file, None, value), start) {
            (ExprResolution::Pool(pool), None) => start = Some((pool, *ordinal)),
            (ExprResolution::Pool(pool), Some((first, _))) => shared &= pool == first,
            (ExprResolution::Param(_) | ExprResolution::Other, Some(_)) => shared = false,
            (ExprResolution::Param(_) | ExprResolution::Other, None) => {}
        }
        // Each instance calls the factory again, and gets a pool of its own.
        if let (ArgExpr::Call(offset), Some((pool, _))) = (value, start) {
            if pool == starting_at(file, *offset) {
                return Some((pool, true));
            }
        }
    }
    let (pool, ordinal) = start?;
    Some(if shared {
        (pool, false)
    } else {
        let own = declared(resolver.project.file(file), file, ordinal);
        (own, true)
    })
}

fn constructed(resolver: &PoolResolver<'_>, file: FileId, entries: &Evidence<'_>) -> Found {
    let (project, options) = (resolver.project, resolver.options);
    entries.iter().find_map(|(_, field)| {
        let c = field.construct.as_ref()?;
        let (specifier, path) = (&c.specifier, &c.export_path);
        resolves_to_pool_ctor(project, options, file, specifier, path, c.target_file)
            .then_some((starting_at(file, c.offset), true))
    })
}

fn typed(resolver: &PoolResolver<'_>, file: FileId, entries: &Evidence<'_>) -> Found {
    let (project, options) = (resolver.project, resolver.options);
    entries.iter().find_map(|(ordinal, field)| {
        names_pool(project, options, file, field.type_name.as_deref()?)
            .then(|| (declared(project.file(file), file, *ordinal), true))
    })
}
