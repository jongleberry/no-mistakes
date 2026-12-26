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
        let mut pages = Vec::new();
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
