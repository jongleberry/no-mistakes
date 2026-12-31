use super::{matcher, RouteIndex};
use crate::nextjs_redirect_destinations::mappings::Phase;

impl RouteIndex {
    /// A mounted Next app matches the browser pathname, including any mount
    /// already present in the configured Playwright base URL.
    pub fn normalize_visit(&self, raw: &str, bases: &[String]) -> Option<String> {
        use crate::url::{comparable_origin, normalize_url, split_origin};
        if !self.aliases.mount.is_empty() {
            if let Some((origin, path)) = split_origin(raw) {
                let origin = comparable_origin(origin);
                return bases
                    .iter()
                    .filter_map(|base| split_origin(base))
                    .any(|(base, _)| comparable_origin(base) == origin)
                    .then(|| path.to_owned());
            }
        }
        normalize_url(raw, bases)
    }

    pub fn shadows_page(&self, page: &str) -> bool {
        self.aliases.shadows_page_with(page, |phase, source| {
            self.aliases.local(source).is_some_and(|local| {
                if local.contains(':') {
                    self.covers_fallback(local)
                } else {
                    self.filesystem_first(phase, local).is_some()
                }
            })
        })
    }

    // Capture names represent arbitrary nonempty segments. A repeated tail
    // needs a filesystem catch-all. An optional tail also needs its prefix.
    fn covers_fallback(&self, source: &str) -> bool {
        let parts = matcher::pattern_segments(source);
        let matches = |segments: &[&str], repeated: bool| {
            let handlers = self
                .handlers
                .iter()
                .flat_map(|index| index.candidates(segments));
            self.candidates(segments)
                .into_iter()
                .chain(handlers)
                .any(|route| {
                    (!repeated
                        || route
                            .segments
                            .last()
                            .is_some_and(|last| matches!(last.as_str(), "*" | "**")))
                        && matcher::matches_segments(segments, &route.segments)
                })
        };
        let optional = source.ends_with(['?', '*']);
        matches(&parts, source.ends_with(['+', '*']))
            && (!optional || matches(&parts[..parts.len() - 1], false))
    }

    fn filesystem_first(&self, phase: Phase, local: &str) -> Option<bool> {
        if matches!(phase, Phase::After | Phase::Fallback) {
            if let Some(&page) = self.before_rewrites.get(local) {
                return Some(page);
            }
        }
        if phase == Phase::Fallback {
            let page = self.best_filesystem_match(local);
            let handler = self
                .handlers
                .as_ref()
                .and_then(|h| h.best_filesystem_match(local));
            if handler > page {
                return Some(false);
            }
            return page.map(|_| true);
        }
        None
    }

    pub fn uses_config(&self, url: &str) -> bool {
        let (target, alias, _) = self.resolve_visit(url);
        alias
            || (self.sveltekit_base_unreadable && self.next_config.is_some())
            || self
                .aliases
                .conditional_source(matcher::reference_path(url))
            || (!self.aliases.mount.is_empty()
                && target.is_some_and(|path| !self.filesystem_matches(&path).is_empty()))
    }

    pub fn uncertain_alias(&self, url: &str) -> bool {
        self.resolve_visit(url).2
    }

    pub(super) fn mapped_url<'a>(&self, url: &'a str) -> Option<std::borrow::Cow<'a, str>> {
        self.resolve_visit(url).0
    }

    pub(super) fn resolve_visit<'a>(
        &self,
        url: &'a str,
    ) -> (Option<std::borrow::Cow<'a, str>>, bool, bool) {
        let path = matcher::reference_path(url);
        let local = self.aliases.local(path);
        let handler = |path: &str| {
            self.handlers
                .as_ref()
                .and_then(|h| h.best_filesystem_match(path))
        };
        let non_page = |path: &str| {
            self.public_files.contains(path)
                || handler(path).is_some_and(|score| Some(score) > self.best_filesystem_match(path))
        };
        let Some((phase, destination)) = self.aliases.resolve(path) else {
            let page = local.filter(|path| !non_page(path));
            return (page.map(Into::into), false, false);
        };
        if let Some(page) = local.and_then(|path| self.filesystem_first(phase, path)) {
            return (local.filter(|_| page).map(Into::into), false, false);
        }
        let Some(target) = destination else {
            return (None, true, true);
        };
        ((!non_page(&target)).then(|| target.into()), true, false)
    }
}
