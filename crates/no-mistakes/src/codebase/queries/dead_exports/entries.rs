use super::super::reverse::find_export_index;
use crate::codebase::ts_symbols::{Export, FileSymbols};

// Each entry pairs the display name with the matching export (when one
// exists), so default and `export *` rows are looked up correctly even when
// names are passed explicitly.
pub(super) fn collect<'a>(
    symbols: &'a FileSymbols,
    names: &[String],
) -> Vec<(String, Option<&'a Export>, bool)> {
    let cjs_start = symbols
        .exports
        .len()
        .saturating_sub(symbols.commonjs_exports);
    if names.is_empty() {
        symbols
            .exports
            .iter()
            .enumerate()
            .filter(|(index, _)| !symbols.is_split_type(*index))
            .map(|(index, export)| (export.name.clone(), Some(export), index >= cjs_start))
            .collect()
    } else {
        names
            .iter()
            .map(|name| {
                let index = find_export_index(symbols, name);
                (
                    name.clone(),
                    index.map(|index| &symbols.exports[index]),
                    index.is_some_and(|index| index >= cjs_start),
                )
            })
            .collect()
    }
}
