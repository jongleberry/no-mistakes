use super::{matcher, RouteIndex, RouteTarget};

impl RouteIndex {
    // Alias sources live in browser space, even when the page lookup has
    // stripped the app mount. These candidates only explain uncertainty.
    pub(super) fn possible_alias_pages(&self, browser: &str) -> Vec<&RouteTarget> {
        if !browser.contains("${") {
            return Vec::new();
        }
        let folded = browser.to_ascii_lowercase();
        let reference = matcher::reference_segments(&folded);
        let mut pages = self.possible_mounted_pages(browser);
        for (source, (destination, _)) in &self.aliases.entries {
            if matcher::can_match_segments(&reference, &matcher::pattern_segments(source)) {
                pages.extend(self.filesystem_matches(destination));
            }
        }
        for target in self.aliases.capture_targets(Some(browser)) {
            let prefix: Vec<_> = matcher::pattern_segments(target)
                .into_iter()
                .take_while(|part| !part.starts_with(':'))
                .collect();
            pages.extend(
                self.root
                    .iter()
                    .chain(&self.dynamic_first)
                    .chain(self.literal_first.values().flatten())
                    .filter(|route| {
                        prefix.iter().zip(&route.segments).all(|(value, segment)| {
                            super::is_dynamic_pattern_segment(segment) || *value == segment
                        })
                    }),
            );
        }
        pages
    }
}

impl RouteIndex {
    pub fn possible_mount(&self, browser: Option<&str>) -> bool {
        if self.aliases.mount.is_empty() {
            return false;
        }
        let Some(browser) = browser else {
            return true;
        };
        let mount = matcher::pattern_segments(&self.aliases.mount);
        let visit = matcher::reference_segments(browser);
        visit
            .get(..mount.len())
            .is_some_and(|prefix| matcher::can_match_segments(prefix, &mount))
    }

    fn possible_mounted_pages(&self, browser: &str) -> Vec<&RouteTarget> {
        if self.aliases.local(browser).is_some() || !self.possible_mount(Some(browser)) {
            return Vec::new();
        }
        let mount = matcher::pattern_segments(&self.aliases.mount);
        let visit = matcher::reference_segments(browser);
        let local = &visit[mount.len()..];
        self.root
            .iter()
            .chain(&self.dynamic_first)
            .chain(self.literal_first.values().flatten())
            .filter(|route| matcher::can_match_segments(local, &route.segments))
            .collect()
    }
}
