//! Named lists inside include() remain live after publication. Resolve them
//! after the module body, retaining object identity across reassignments.
use super::{Expr, Reader, Urls};
use std::collections::BTreeSet;

impl Reader<'_> {
    pub(super) fn hold(&mut self, target: &Expr, prefix: &str) -> bool {
        let Expr::Name(name) = target else {
            return false;
        };
        let key = name.id.as_str();
        let Some((&id, list)) = self.identities.get(key).zip(self.lists.get(key)) else {
            return false;
        };
        self.held.entry(id).or_insert_with(|| list.clone());
        self.result
            .live
            .push((prefix.to_owned(), id, self.line(target)));
        true
    }

    pub(super) fn expand(&mut self) {
        let mut pending: Vec<_> = self
            .result
            .live
            .drain(..)
            .map(|item| (item, BTreeSet::new()))
            .collect();
        while let Some(((prefix, id, line), mut seen)) = pending.pop() {
            if !seen.insert(id) {
                self.result
                    .gaps
                    .push((line, "Unresolved cyclic Django include".into()));
                continue;
            }
            self.result.append(&self.held[&id], &prefix);
            pending.extend(self.result.live.drain(..).map(|item| (item, seen.clone())));
        }
    }
}

impl Urls {
    pub(super) fn append(&mut self, list: &Self, prefix: &str) {
        self.routes
            .extend(list.routes.iter().cloned().map(|mut route| {
                route.path.insert_str(0, prefix);
                route
            }));
        self.includes.extend(
            list.includes
                .iter()
                .map(|(path, module, line)| (format!("{prefix}{path}"), module.clone(), *line)),
        );
        self.live.extend(
            list.live
                .iter()
                .map(|(path, id, line)| (format!("{prefix}{path}"), *id, *line)),
        );
        self.gaps.extend(list.gaps.iter().cloned());
    }
}
