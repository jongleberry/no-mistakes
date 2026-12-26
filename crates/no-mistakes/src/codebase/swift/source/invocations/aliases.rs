use super::index::Index;
use super::modules::Modules;
use super::signature::Parameter;
use super::types::SwiftTypeAlias;
use crate::codebase::swift::{SwiftFactMap, SwiftFileFacts};
use crate::fx::{fx_map, fx_set, FxHashMap};
use std::borrow::Cow;

type Binding<'a> = (&'a SwiftFileFacts, &'a SwiftTypeAlias);
pub(super) struct Aliases<'a>(FxHashMap<usize, FxHashMap<&'a str, Vec<Binding<'a>>>>);

impl<'a> Aliases<'a> {
    pub fn new(facts: &'a SwiftFactMap, modules: &Modules<'_>) -> Self {
        let mut aliases = Self(fx_map());
        for file in facts.files.values() {
            for alias in file
                .invocations
                .typealiases
                .iter()
                .filter(|a| a.block_id == 0)
            {
                for &id in modules.owners(file) {
                    aliases
                        .0
                        .entry(id)
                        .or_default()
                        .entry(&alias.alias)
                        .or_default()
                        .push((file, alias));
                }
            }
        }
        aliases
    }

    pub fn bind(
        &self,
        index: &Index<'_>,
        file: &SwiftFileFacts,
        visible: &[usize],
        params: &'a [Parameter],
    ) -> Cow<'a, [Parameter]> {
        let mut bound = Cow::Borrowed(params);
        for (i, p) in params.iter().enumerate() {
            let Some(name) = p.alias.as_deref().filter(|_| !p.closure) else {
                continue;
            };
            match self.closure(index, file, visible, name) {
                Some(true) => bound.to_mut()[i].closure = true,
                Some(false) => {}
                None => bound.to_mut()[i].uncertain = true,
            }
        }
        bound
    }

    // Follow aliases in the declaring file's import context, not the caller's.
    fn closure<'b>(
        &'b self,
        index: &Index<'_>,
        mut file: &'b SwiftFileFacts,
        visible: &[usize],
        mut raw: &'b str,
    ) -> Option<bool> {
        let mut context = Cow::Borrowed(visible);
        let mut seen = fx_set();
        loop {
            let (module, name) = raw
                .split_once('.')
                .filter(|(prefix, _)| {
                    index
                        .modules
                        .for_symbol(file, &context, raw)
                        .iter()
                        .any(|&id| index.modules.name(id) == *prefix)
                })
                .map_or((None, raw), |(m, n)| (Some(m), n));
            let ids = index.modules.for_symbol(file, &context, name);
            let mut found = None;
            for &id in ids
                .iter()
                .filter(|&&id| module.is_none_or(|m| index.modules.name(id) == m))
            {
                let nominal = index
                    .types
                    .get(&id)
                    .is_some_and(|types| types.contains_key(name));
                let aliases = self.0.get(&id).and_then(|a| a.get(name)).map(|items| {
                    items.iter().filter(|(source, alias)| {
                        if id != context[0] {
                            alias.exported
                        } else {
                            !alias.file_only || file.path == source.path
                        }
                    })
                });
                let mut accessible = aliases.into_iter().flatten();
                let alias = accessible.next();
                if accessible.next().is_some() {
                    return None;
                }
                if nominal || alias.is_some() {
                    if found.is_some() {
                        return None;
                    }
                    found = Some((id, alias));
                    if id == context[0] {
                        break;
                    }
                }
            }
            let Some((id, bindings)) = found else {
                // Intrinsic scalar types cannot accept a trailing closure.
                return matches!(
                    name,
                    "Int" | "String" | "Bool" | "Double" | "Float" | "UInt" | "Character"
                )
                .then_some(false);
            };
            let Some(&(source, alias)) = bindings else {
                return Some(false);
            };
            if alias.closure {
                return Some(true);
            }
            if !seen.insert((id, name)) {
                return None;
            }
            file = source;
            raw = &alias.target;
            context = Cow::Owned(index.modules.visible(file, id));
        }
    }
}
