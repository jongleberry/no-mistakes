use super::expressions::UNREADABLE_PART;
use super::{Arguments, Evaluator, Navigations, Site, Value, Values};
use crate::navigation::ir::entries;
use crate::playwright_urls::callee::is_candidate_url;

impl Evaluator<'_> {
    /// Remember `receiver.goto(url)` when no project code answers the call, so the
    /// receiver is a browser page or can be one.
    pub(super) fn record_navigation(&mut self, call: Site, open: bool, arguments: &Arguments) {
        let url = arguments.get(0);
        // `goto()` without an argument is not a navigation.
        if open && !matches!(url, Values::One(Value::Undefined)) {
            self.navigations.insert(call, url);
        } else {
            self.navigations.remove(&call);
        }
    }

    pub(super) fn navigations(&self) -> Navigations {
        let mut found = Navigations::default();
        for (&(file, call), urls) in &self.navigations {
            let origin = self.files[file as usize].origin;
            let path = &self.files[origin as usize].path;
            let lines = entries(&self.facts(file).lines, call);
            let mut readable = !urls.is_empty();
            for url in urls.iter() {
                let Value::Text(text) = url else {
                    readable = false;
                    continue;
                };
                let text = &*self.texts[text as usize];
                if has_unreadable_host(text) {
                    readable = false;
                } else if is_candidate_url(text) {
                    found.urls.insert(text.to_owned());
                    if text.contains(UNREADABLE_PART) {
                        let calls = lines.clone();
                        found
                            .partial
                            .extend(calls.map(|line| (text.to_owned(), path.clone(), line)));
                    }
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
