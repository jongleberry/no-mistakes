use super::super::exports::{Binding, Modules};
use no_mistakes_core::codebase::ts_source::facts::cross_module::jsx::{Component, Shape, Tag};
use std::path::Path;

pub(super) fn component<'a>(
    modules: &Modules<'a>,
    path: &'a Path,
    tag: &'a Tag,
) -> Option<(&'a Path, &'a Component)> {
    let Tag::Component(symbol, member) = tag else {
        return None;
    };
    let (symbols, jsx) = modules.jsx(path)?;
    if member.is_none() {
        if let Some(component) = jsx.components.get(symbol) {
            return Some((path, component));
        }
    }
    let import = symbols
        .imports
        .iter()
        .find(|import| !import.is_type_only && jsx.roots.get(&import.local) == Some(symbol))?;
    let binding = modules.imported(path, &import.source, &import.imported, false);
    let binding = match (binding, member) {
        (Binding::Namespace(file), Some(member)) => modules.named(file, member, false),
        (Binding::Local(..), None) => binding,
        _ => return None,
    };
    let Binding::Local(file, name) = binding else {
        return None;
    };
    let (_, jsx) = modules.jsx(file)?;
    let component = if name == "default" {
        jsx.default_component.as_ref()?
    } else {
        jsx.components.get(jsx.roots.get(name)?)?
    };
    Some((file, component))
}

pub(super) fn returned<'a>(
    modules: &Modules<'a>,
    path: &Path,
    symbol: oxc_semantic::SymbolId,
) -> Option<&'a Shape> {
    let (symbols, jsx) = modules.jsx(path)?;
    let import = symbols
        .imports
        .iter()
        .find(|import| !import.is_type_only && jsx.roots.get(&import.local) == Some(&symbol))?;
    let Binding::Local(file, name) =
        modules.imported(path, &import.source, &import.imported, false)
    else {
        return None;
    };
    modules.file(file)?.1.returns.get(name)
}
