//! Pair each head application with the same application at the merge base.

use super::applications::Application;
use std::collections::HashSet;

/// Where a head application is declared now.
#[derive(Debug, Clone, Copy)]
pub struct HeadApplication<'a> {
    pub name: Option<&'a str>,
    pub file: &'a str,
    pub ordinal: usize,
}

#[derive(Debug, PartialEq)]
pub enum BaseMatch<'a> {
    Found(&'a Application),
    /// The base repeats the name, so any of these may be the one meant. Compare
    /// against each and keep every finding: recall over precision.
    Ambiguous(Vec<&'a Application>),
    /// No base counterpart; every entry is new. `reason` says why.
    New {
        reason: String,
    },
}

/// Matches base applications at most once, so a new application placed where
/// a moved one used to sit cannot inherit its allow list.
#[derive(Default)]
pub struct Matcher {
    claimed: HashSet<usize>,
}

impl Matcher {
    /// A named application matches the base application of the same name in
    /// any file. An unnamed one matches the unnamed base application at the
    /// same file and position. Anything else is new.
    pub fn find<'a>(
        &mut self,
        base: &'a [Application],
        head: HeadApplication<'_>,
    ) -> BaseMatch<'a> {
        // A name the base repeats cannot say which application is meant, so no
        // single ceiling may stand in for it.
        let same_name: Vec<&Application> = head
            .name
            .map(|name| {
                base.iter()
                    .filter(|app| app.name.as_deref() == Some(name))
                    .collect()
            })
            .unwrap_or_default();
        if same_name.len() > 1 {
            return BaseMatch::Ambiguous(same_name);
        }
        let hit = match head.name {
            Some(name) => base.iter().enumerate().find(|(index, app)| {
                !self.claimed.contains(index) && app.name.as_deref() == Some(name)
            }),
            None => base.iter().enumerate().find(|(index, app)| {
                !self.claimed.contains(index)
                    && app.name.is_none()
                    && app.file == head.file
                    && app.ordinal == head.ordinal
            }),
        };
        if let Some((index, app)) = hit {
            self.claimed.insert(index);
            return BaseMatch::Found(app);
        }
        let reason = match head.name {
            Some(name) => format!("no application named `{name}` at the merge base"),
            None => format!(
                "it has no name and no unnamed application was at {} position {} at the merge base",
                head.file,
                head.ordinal + 1
            ),
        };
        BaseMatch::New { reason }
    }
}
