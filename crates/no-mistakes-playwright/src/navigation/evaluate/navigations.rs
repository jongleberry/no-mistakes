use super::expressions::UNREADABLE_PART;
use super::{Arguments, Cell, Evaluator, Site, Value};
use crate::navigation::ir::entries;
use crate::playwright_urls::callee::is_candidate_url;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// What the code reachable from one spec opens.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Navigations {
    /// Values passed to `goto` that are a path or an absolute URL.
    pub urls: BTreeSet<String>,
    /// Relative destinations need the discovering project's base before matching.
    pub relative: BTreeSet<(String, PathBuf, u32)>,
    /// The file and line of each `goto` with an argument that is not readable.
    pub unreadable: BTreeSet<(PathBuf, u32)>,
    /// Each of `urls` with an unknown part, with the file and line of its `goto`.
    pub partial: BTreeSet<(String, PathBuf, u32)>,
    /// Each absolute URL in `urls`, with the file and line of its `goto`.
    pub absolute: BTreeSet<(String, PathBuf, u32)>,
    /// Files the spec uses that do not parse, so what they open is not known.
    pub unparsed: BTreeSet<PathBuf>,
}

impl Evaluator<'_> {
    /// Remember `receiver.goto(url)` when no project code answers the call, so the
    /// receiver is a browser page or can be one.
    pub(super) fn record_navigation(&mut self, call: Site, open: bool, arguments: &Arguments) {
        if open {
            self.navigations.insert(call, arguments.get(0));
        } else {
            self.navigations.remove(&call);
        }
    }

    pub(super) fn navigations(&mut self) -> Navigations {
        let mut found = Navigations {
            unparsed: std::mem::take(&mut self.unparsed),
            ..Navigations::default()
        };
        // Option cells combine all describe scopes. A project base alone
        // cannot establish which scope supplied this goto's effective base.
        let overridden = self
            .text_ids
            .get("baseURL")
            .is_some_and(|id| self.cells.contains_key(&Cell::Option(*id)));
        for (&(file, call), urls) in &self.navigations {
            let origin = self.files[file as usize].origin;
            let path = &self.files[origin as usize].path;
            let lines = entries(&self.facts(file).lines, call);
            let mut readable = !urls.is_empty();
            for url in urls.iter() {
                let text = match url {
                    Value::Text(text) => &*self.texts[text as usize],
                    // `goto(isAdmin && '/admin')` opens nothing when it is falsy.
                    Value::Falsy => continue,
                    _ => {
                        readable = false;
                        continue;
                    }
                };
                if has_unreadable_host(text) {
                    readable = false;
                } else if is_candidate_url(text) {
                    found.urls.insert(text.to_owned());
                    let calls = lines
                        .clone()
                        .map(|line| (text.to_owned(), path.clone(), line));
                    if text.contains(UNREADABLE_PART) {
                        found.partial.extend(calls.clone());
                    }
                    if !text.starts_with('/') {
                        found.absolute.extend(calls);
                    }
                } else if !overridden
                    && !text.contains(UNREADABLE_PART)
                    && crate::url::relative_goto(text)
                {
                    found.relative.extend(
                        lines
                            .clone()
                            .map(|line| (text.to_owned(), path.clone(), line)),
                    );
                } else if !has_scheme(text) {
                    // A relative URL depends on a base the analysis may not know.
                    readable = false;
                }
            }
            if !readable {
                found
                    .unreadable
                    .extend(lines.map(|line| (path.clone(), line)));
            }
        }
        found
    }
}

/// `http://localhost:${port}/path` names no host to compare with the base URL.
fn has_unreadable_host(url: &str) -> bool {
    url.split_once("://").is_some_and(|(_, rest)| {
        rest.split('/')
            .next()
            .is_some_and(|host| host.contains(UNREADABLE_PART))
    })
}

/// `about:blank`, `data:...` and similar URLs never open an application page.
fn has_scheme(url: &str) -> bool {
    url.split_once(':').is_some_and(|(scheme, _)| {
        scheme.starts_with(|first: char| first.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "+-.".contains(character))
    })
}
