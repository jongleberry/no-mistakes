use super::super::exports::{Binding, Modules};
use crate::codebase::ts_source::facts::cross_module::jsx::{Component, Tag};
use std::path::Path;

pub(super) fn component<'a>(
    modules: &Modules<'a>,
    path: &'a Path,
    tag: &'a Tag,
) -> Option<(&'a Path, &'a Component)> {
    let Tag::Component(symbol, member) = tag else {
        return None;
    };
    let (symbols, facts) = modules.file(path)?;
    if member.is_none() {
        if let Some(component) = facts.jsx.components.get(symbol) {
            return Some((path, component));
        }
    }
    let import = symbols.imports.iter().find(|import| {
        !import.is_type_only && facts.jsx.roots.get(&import.local) == Some(symbol)
    })?;
    let binding = modules.imported(path, &import.source, &import.imported, false);
    let binding = match (binding, member) {
        (Binding::Namespace(file), Some(member)) => modules.named(file, member, false),
        (Binding::Local(..), None) => binding,
        _ => return None,
    };
    let Binding::Local(file, name) = binding else {
        return None;
    };
    let (_, facts) = modules.file(file)?;
    let component = if name == "default" {
        facts.jsx.default_component.as_ref()?
    } else {
        facts.jsx.components.get(facts.jsx.roots.get(name)?)?
    };
    Some((file, component))
}
