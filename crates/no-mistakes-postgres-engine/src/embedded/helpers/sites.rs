use super::summary::{ImportedSite, SiteArg, SiteKind};
use super::GivenCall;

/// Imported-helper calls seen during one walk. A call expression can be
/// recovered more than once (provenance, composition, alternatives), so each
/// distinct shape at one source offset is interned to a single hole index.
#[derive(Default)]
pub struct Sites {
    list: Vec<ImportedSite>,
    starts: Vec<u32>,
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

    /// The statement of helper call `index` after `call` got it too. The text
    /// recorded for an earlier executor keeps the site without that call.
    pub(crate) fn given(&mut self, index: usize, call: GivenCall) -> usize {
        let mut site = self.list[index].clone();
        site.given.push(call);
        self.push(self.starts[index], site)
    }

    /// What `call` adds to a statement that helper call `index` returned and
    /// that was appended to since.
    pub(crate) fn given_after(&mut self, index: usize, call: GivenCall, line: u32) -> usize {
        let start = call.span.0;
        let site = ImportedSite {
            local: String::new(),
            member: None,
            kind: SiteKind::Given(index),
            args: vec![SiteArg::Builder],
            value_used: false,
            line,
            constant: None,
            given: vec![call],
        };
        self.push(start, site)
    }

    /// The site, when it is a helper call that can return a statement.
    pub(crate) fn returns_statement(&self, index: usize) -> bool {
        self.list.get(index).is_some_and(|site| {
            site.kind == SiteKind::Sql && site.member.is_none() && site.constant.is_none()
        })
    }

    fn push(&mut self, start: u32, site: ImportedSite) -> usize {
        self.list.push(site);
        self.starts.push(start);
        self.list.len() - 1
    }

    pub(crate) fn source_offset(&self, index: usize) -> Option<u32> {
        self.starts.get(index).copied()
    }

    pub(crate) fn into_list(self) -> Vec<ImportedSite> {
        self.list
    }
}
