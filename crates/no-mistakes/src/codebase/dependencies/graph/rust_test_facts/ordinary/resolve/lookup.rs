use super::super::names::{Entry, Names};
use super::{Found, Kind, Trace};
use crate::codebase::dependencies::graph::rust_test_facts::syntax::{ScopedPath, Visible};

impl Kind {
    /// An expression, type or macro path ends in an item, never a module.
    pub(super) fn of(path: &ScopedPath) -> Self {
        match (path.import, path.macro_call) {
            (Some(false), true) => Self::Macro,
            (Some(false), false) => Self::Other,
            _ => Self::Any,
        }
    }

    pub(super) fn fits(self, is_macro: bool) -> bool {
        match self {
            Self::Any => true,
            Self::Macro => is_macro,
            Self::Other | Self::Prefix => !is_macro,
        }
    }
}

impl Names<'_> {
    /// Whether code in the module `from` can see a name declared in `owner`.
    fn sees(&self, from: usize, owner: usize, visible: Visible) -> bool {
        let up = match visible {
            Visible::Everywhere => return true,
            Visible::Up(count) => count,
            Visible::Depth(depth) => self.nodes[owner].depth.saturating_sub(depth),
        };
        let above = |node: usize| std::iter::successors(Some(node), |&n| self.nodes[n].parent);
        above(owner)
            .nth(up)
            .is_some_and(|limit| above(from).any(|node| node == limit))
    }
}

impl<'a> Trace<'_, 'a> {
    /// Everything `name` can mean in a module, or `None` if the module does not
    /// hold it. Repeated names exist only under exclusive conditions or in
    /// separate namespaces, so each one is a real declaration.
    pub(super) fn lookup(
        &mut self,
        node: usize,
        name: &str,
        kind: Kind,
        importer: Option<usize>,
        above: &mut Vec<usize>,
    ) -> Option<Vec<Found<'a>>> {
        let names = self.names;
        let module = &names.nodes[node];
        let visible_here = |visible| importer.is_none_or(|from| names.sees(from, node, visible));
        let mut known = false;
        let mut found = Vec::new();
        for (key, entry) in module
            .names
            .get_key_value(name)
            .into_iter()
            .flat_map(|(k, entries)| entries.iter().map(move |e| (*k, e)))
        {
            match *entry {
                // A module can be imported or qualify a path, but cannot
                // shadow a glob-imported function at the end of a call.
                Entry::Module(visible)
                    if matches!(kind, Kind::Any | Kind::Prefix) && visible_here(visible) =>
                {
                    let children = module.children.get(key).into_iter().flatten();
                    let before = found.len();
                    found.extend(children.map(|&child| Found::Module(child)));
                    if found.len() > before {
                        self.hops.push((module.file, key.to_owned()));
                    }
                }
                Entry::Value(..) if kind == Kind::Prefix => continue,
                Entry::Item(file, visible) | Entry::Value(file, visible)
                    if visible_here(visible) && kind.fits(false) =>
                {
                    self.files.push(file);
                    found.push(Found::Item(file, key, node));
                }
                Entry::Macro(file, visible) if visible_here(visible) && kind.fits(true) => {
                    self.files.push(file);
                    found.push(Found::Item(file, key, node));
                }
                Entry::Import(file, path, visible)
                    if visible_here(visible) && !self.is_open(path) =>
                {
                    let Some(hits) = self.import(node, file, path, kind) else {
                        continue;
                    };
                    if !hits.is_empty() {
                        self.hops.push((file, key.to_owned()));
                    }
                    found.extend(hits);
                }
                _ => continue,
            }
            known = true;
        }
        // Modules can import each other. Only the modules being searched are
        // skipped, because two globs can reach the same module.
        if !known && !above.contains(&node) {
            above.push(node);
            for &index in &module.globs {
                let glob = &names.globs[index];
                if !visible_here(glob.declared.visible) {
                    continue;
                }
                for &target in &glob.targets {
                    if let Some(hits) = self.lookup(target, name, kind, Some(node), above) {
                        self.files.push(glob.file);
                        self.hops.push((glob.file, name.to_owned()));
                        found.extend(hits);
                        known = true;
                    }
                }
            }
            above.pop();
        }
        known.then_some(found)
    }
}
