//! Which syntax a source file may contain.

use super::ParserReturn;
use oxc_allocator::Allocator;
use oxc_span::{SourceType, UnknownExtension};
use std::path::Path;

/// The syntax that the extension of `path` allows. JSX is common in `.js`,
/// `.mjs` and `.cjs` files, and it only adds to JavaScript: a `<` where an
/// expression starts has no other meaning there. OXC allows it only in `.jsx`.
pub fn source_type(path: &Path) -> Result<SourceType, UnknownExtension> {
    if let Some(ext) = path.extension().and_then(|ext| ext.to_str()) {
        if ext.eq_ignore_ascii_case("mtsx") {
            return Ok(SourceType::mjs().with_typescript(true).with_jsx(true));
        }
        if ext.eq_ignore_ascii_case("ctsx") {
            return Ok(SourceType::cjs().with_typescript(true).with_jsx(true));
        }
    }
    let kind = SourceType::from_path(path)?;
    Ok(kind.with_jsx(kind.is_jsx() || kind.is_javascript()))
}

/// Parse `path` as TypeScript, which is how exported symbols are read. `kind` is
/// `ts` or `tsx`. A JavaScript file is read with JSX, and without it only when
/// that fails: generics written for Flow (`<T>(value: T) => value`) parse as
/// TypeScript but not as TSX.
pub fn parse_symbols<'a>(
    path: &Path,
    allocator: &'a Allocator,
    source: &'a str,
    kind: SourceType,
) -> ParserReturn<'a> {
    let parse = |kind| super::parse(path, allocator, source, kind);
    if kind.is_jsx() || !source_type(path).is_ok_and(SourceType::is_javascript) {
        return parse(kind);
    }
    let with_jsx = parse(kind.with_jsx(true));
    if !with_jsx.fatal_error && with_jsx.diagnostics.is_empty() {
        return with_jsx;
    }
    let plain = parse(kind);
    if plain.fatal_error {
        with_jsx
    } else {
        plain
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
