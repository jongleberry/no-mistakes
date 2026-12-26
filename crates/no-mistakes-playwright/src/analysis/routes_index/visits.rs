use super::{matcher, RouteIndex};

impl RouteIndex {
    pub fn uses_config(&self, url: &str) -> bool {
        let (target, alias, _) = self.resolve_visit(url);
        alias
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
        use crate::nextjs_redirect_destinations::mappings::Phase;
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
        if matches!(phase, Phase::After | Phase::Fallback) {
            if let Some(&page) = local.and_then(|path| self.before_rewrites.get(path)) {
                return (local.filter(|_| page).map(Into::into), false, false);
            }
        }
        if let (Phase::Fallback, Some(local)) = (phase, local) {
            let page = self.best_filesystem_match(local);
            if handler(local) > page {
                return (None, false, false);
            }
            if page.is_some() {
                return (Some(local.into()), false, false);
            }
        }
        let Some(target) = destination else {
            return (None, true, true);
        };
        ((!non_page(&target)).then(|| target.into()), true, false)
    }
}
