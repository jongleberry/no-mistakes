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
        // A name the base repeats cannot say which application is meant; compare
        // against nothing so a raise cannot hide behind the wrong ceiling.
        let repeated = head.name.is_some_and(|name| {
            base.iter()
                .filter(|app| app.name.as_deref() == Some(name))
                .count()
                > 1
        });
        if repeated {
            return BaseMatch::New {
                reason: format!(
                    "several applications named `{}` existed at the merge base",
                    head.name.unwrap_or_default()
                ),
            };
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
