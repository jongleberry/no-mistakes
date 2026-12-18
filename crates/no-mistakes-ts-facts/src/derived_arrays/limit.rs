use super::Val;

/// Values stay far smaller than any identifier set needs; a bound keeps nested
/// callbacks from growing a one-member set exponentially.
pub(super) fn too_large(value: &Val) -> bool {
    fn size(value: &Val) -> usize {
        match value {
            Val::Obj(fields) => 1 + fields.iter().map(|(_, v)| size(v)).sum::<usize>(),
            Val::Arr(items) => 1 + items.iter().map(size).sum::<usize>(),
            _ => 1,
        }
    }
    size(value) > 256
}
