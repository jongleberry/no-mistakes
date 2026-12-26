use super::returns::ReturnAlias;
use super::{Mutation, SymbolId, Writes};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Wrapper {
    None,
    Shallow,
    Slot(Option<String>),
}

/// None within a path means a computed key that might name any property.
#[derive(Clone)]
pub(super) struct Target {
    pub(super) symbol: SymbolId,
    pub(super) path: Vec<Option<String>>,
    pub(super) wrapper: Wrapper,
}

impl Target {
    pub(super) fn direct(symbol: SymbolId, path: Vec<Option<String>>) -> Self {
        Self {
            symbol,
            path,
            wrapper: Wrapper::None,
        }
    }

    pub(super) fn wrap_shallow(mut self) -> Self {
        if self.wrapper == Wrapper::None {
            self.wrapper = Wrapper::Shallow;
        }
        self
    }

    pub(super) fn wrap_slot(mut self, key: Option<String>) -> Self {
        self.wrapper = Wrapper::Slot(key);
        self
    }

    pub(super) fn unwrapped(mut self) -> Self {
        self.wrapper = Wrapper::None;
        self
    }

    pub(super) fn step(mut self, key: Option<String>) -> Option<Self> {
        match &self.wrapper {
            Wrapper::None => {
                self.path.push(key);
                Some(self)
            }
            Wrapper::Shallow => {
                self.wrapper = Wrapper::None;
                self.path.push(key);
                Some(self)
            }
            Wrapper::Slot(slot) => (slot.is_none() || key.is_none() || slot == &key).then(|| {
                self.wrapper = Wrapper::None;
                self
            }),
        }
    }

    pub(super) fn apply(&self, suffix: &[Option<String>], cause: Mutation) -> Option<Self> {
        let mut next = self.clone();
        next.wrapper = Wrapper::None;
        match &self.wrapper {
            Wrapper::None => {
                next.path.extend_from_slice(suffix);
                Some(next)
            }
            Wrapper::Shallow => {
                if cause == Mutation::Write && suffix.len() <= 1 {
                    return None;
                }
                next.path.extend_from_slice(suffix);
                Some(next)
            }
            Wrapper::Slot(slot) => {
                if suffix.is_empty() {
                    return (cause == Mutation::Call).then_some(next);
                }
                if slot.is_some() && suffix[0].is_some() && slot != &suffix[0] {
                    return None;
                }
                if cause == Mutation::Write && suffix.len() == 1 {
                    return None;
                }
                next.path.extend_from_slice(&suffix[1..]);
                Some(next)
            }
        }
    }

    pub(super) fn compose(mut self, alias: &ReturnAlias) -> Option<Self> {
        for seg in &alias.path {
            self = self.step(seg.clone())?;
        }
        Some(match &alias.wrapper {
            Wrapper::None => self,
            Wrapper::Shallow => self.wrap_shallow(),
            Wrapper::Slot(key) => self.wrap_slot(key.clone()),
        })
    }

    fn affects_selection(
        &self,
        name_only: bool,
        selected: bool,
        cause: Mutation,
        strict_all: bool,
    ) -> bool {
        if strict_all {
            return true;
        }
        let path = if selected {
            &self.path[1..]
        } else {
            &self.path[..]
        };
        if path.last().and_then(Option::as_deref) == Some("timeout") {
            return false;
        }
        let Some(Some(field)) = path.first() else {
            return true;
        };
        if name_only {
            return matches!(field.as_str(), "name" | "defineConfig");
        }
        if path.len() > 1 || (field == "metadata" && cause == Mutation::Call) {
            return true;
        }
        !matches!(
            field.as_str(),
            "reporter" | "retries" | "workers" | "metadata" | "outputDir"
        )
    }
}

impl Writes<'_, '_> {
    pub(super) fn invalidate(&mut self, profile: Option<&str>) {
        let mut maps: Vec<_> = self.maps.iter().cloned().collect();
        while let Some((symbol, key)) = maps.pop() {
            for alias in self.aliases.get(&symbol).into_iter().flatten() {
                if alias.path.is_empty()
                    && alias.wrapper == Wrapper::None
                    && self.maps.insert((alias.symbol, key.clone()))
                {
                    maps.push((alias.symbol, key.clone()));
                }
            }
        }
        const MAX_WORKLIST_STATES: usize = 4096;
        const MAX_PATH_DEPTH: usize = 16;
        let mut seen = BTreeSet::new();
        while let Some((target, cause)) = self.pending.pop() {
            let selected = matches!(target.path.first(), Some(Some(key))
                if profile == Some(key.as_str()) || self.maps.contains(&(target.symbol, key.clone())));
            let private = cause == Mutation::Write
                && self.metadata_write(target.symbol, &target.path, selected);
            if !seen.insert((target.symbol, cause, target.path.clone(), private)) {
                continue;
            }
            if seen.len() > MAX_WORKLIST_STATES || target.path.len() > MAX_PATH_DEPTH {
                self.invalidate_all_aliases(target.symbol);
                continue;
            }
            if self.relevant(&target, cause)
                && !private
                && target.affects_selection(self.name_only, selected, cause, self.strict_all)
            {
                self.invalid
                    .entry(target.symbol)
                    .and_modify(|prior| *prior = (*prior).min(cause))
                    .or_insert(cause);
            }
            if let Some(aliases) = self.aliases.get(&target.symbol) {
                for alias in aliases {
                    if let Some(next) = alias.apply(&target.path, cause) {
                        self.pending.push((next, cause));
                    }
                }
            }
        }
    }

    fn invalidate_all_aliases(&mut self, start: SymbolId) {
        let mut stack = vec![start];
        let mut visited = BTreeSet::new();
        while let Some(symbol) = stack.pop() {
            if !visited.insert(symbol) {
                continue;
            }
            self.invalid.insert(symbol, Mutation::Call);
            if let Some(aliases) = self.aliases.get(&symbol) {
                stack.extend(aliases.iter().map(|alias| alias.symbol));
            }
        }
    }
}
