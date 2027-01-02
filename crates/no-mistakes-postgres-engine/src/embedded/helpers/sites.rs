use super::summary::{ImportedSite, SiteArg, SiteKind};
use super::{sentinel, GivenStep};

/// Imported-helper calls seen during one walk. A call expression can be
/// recovered more than once (provenance, composition, alternatives), so each
/// distinct shape at one source offset is interned to a single hole index.
#[derive(Default)]
pub struct Sites {
    pub(super) list: Vec<ImportedSite>,
    /// If projection cannot fill one of these appends, the guarded walk
    /// only proved the statement preceding it.
    pub(super) guarded_appends: crate::fx::FxHashSet<usize>,
    starts: Vec<u32>,
    /// The site of the same helper call before any other call got its statement.
    origins: Vec<usize>,
}

impl Sites {
    pub(crate) fn intern(&mut self, start: u32, site: ImportedSite) -> usize {
        let existing = self
            .list
            .iter()
            .zip(&self.starts)
            .position(|(known, at)| *at == start && *known == site);
        existing.unwrap_or_else(|| self.push(start, site))
    }

    /// The statement that `text` holds before any call got it, and what the
    /// calls after that did. Two texts of one statement have the same first part.
    pub(crate) fn split(&self, text: &str) -> (String, Vec<GivenStep>) {
        let mut holes = sentinel::find_all(text);
        if let ([(_, index)], true) = (holes.as_slice(), sentinel::is_bare(text)) {
            let root = sentinel::encode(self.origins[*index]);
            return (root, self.list[*index].given.clone());
        }
        let (mut end, mut steps) = (text.len(), Vec::new());
        while let Some((range, index)) = holes.pop() {
            let site = &self.list[index];
            if range.end != end || !matches!(site.kind, SiteKind::Given(_)) {
                break;
            }
            steps.splice(0..0, site.given.iter().cloned());
            end = range.start;
        }
        (text[..end].to_string(), steps)
    }

    /// The opposite of [`Self::split`]. The text recorded for an earlier executor
    /// keeps its own site, which does not have the later steps.
    pub(crate) fn after(&mut self, root: &str, steps: Vec<GivenStep>) -> String {
        let Some((at, line)) = steps.iter().find_map(GivenStep::first_location) else {
            return root.to_string();
        };
        let Some((_, index)) = sentinel::find_all(root).into_iter().next() else {
            return root.to_string();
        };
        // A lone hole may still be a string, which no call can change.
        if sentinel::is_bare(root) {
            let mut site = self.list[index].clone();
            site.given = steps;
            let changed = self.intern(self.starts[index], site);
            self.origins[changed] = index;
            return sentinel::encode(changed);
        }
        let site = ImportedSite {
            local: String::new(),
            member: None,
            kind: SiteKind::Given(index),
            args: vec![SiteArg::Builder],
            value_used: false,
            line,
            constant: None,
            given: steps,
        };
        format!("{root}{}", sentinel::encode(self.intern(at, site)))
    }

    /// Source offset of the first helper call in `text`.
    pub(crate) fn made_at(&self, text: &str) -> u32 {
        let first = sentinel::find_all(text).into_iter().next();
        first.map_or(0, |(_, index)| self.starts[index])
    }

    /// A destructured import is only a candidate query until its module is
    /// resolved. Appended text or additional holes no longer qualify.
    pub(crate) fn is_projected_field(&self, text: &str) -> bool {
        let holes = sentinel::find_all(text);
        matches!(holes.as_slice(), [(range, index)] if range.len() == text.len()
        && self.list.get(*index).is_some_and(|site| {
            site.kind == SiteKind::Sql && site.member.is_some() && site.constant.is_none()
                && site.given.is_empty()
        }))
    }

    /// The site, when it is a helper call that can return a statement.
    pub(crate) fn returns_statement(&self, index: usize) -> bool {
        self.list.get(index).is_some_and(|site| {
            matches!(site.kind, SiteKind::Sql | SiteKind::BoundReturn)
                && site.member.is_none()
                && site.constant.is_none()
        })
    }

    /// An append can use a returned statement as a builder only if projection
    /// proves it fresh. Keep the original hole for uses before the append.
    pub(crate) fn fresh_builder(&mut self, text: &str) -> Option<(String, u32)> {
        let holes = sentinel::find_all(text);
        let [(range, index)] = holes.as_slice() else {
            return None;
        };
        if range.len() != text.len() || !self.returns_statement(*index) {
            return None;
        }
        let mut site = self.list[*index].clone();
        if !site.args.is_empty() || !site.given.is_empty() || !site.value_used {
            return None;
        }
        site.kind = SiteKind::BoundReturn;
        let start = self.starts[*index];
        Some((sentinel::encode(self.intern(start, site)), start))
    }

    fn push(&mut self, start: u32, site: ImportedSite) -> usize {
        self.list.push(site);
        self.starts.push(start);
        self.origins.push(self.list.len() - 1);
        self.list.len() - 1
    }

    pub(crate) fn source_offset(&self, index: usize) -> Option<u32> {
        self.starts.get(index).copied()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub(crate) fn note_guarded_append(&mut self, text: &str) {
        for (_, index) in sentinel::find_all(text) {
            if self
                .list
                .get(index)
                .is_some_and(|site| site.kind == SiteKind::Sql && site.constant == Some(true))
            {
                self.guarded_appends.insert(index);
            }
        }
    }
}
