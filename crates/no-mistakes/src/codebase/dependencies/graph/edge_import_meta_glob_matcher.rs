struct ImportGlob {
    full: globset::GlobMatcher,
    segments: Vec<globset::GlobMatcher>,
}

impl ImportGlob {
    fn new(pattern: &str) -> Option<Self> {
        let full = globset::GlobBuilder::new(pattern)
            .literal_separator(true)
            .build()
            .ok()?
            .compile_matcher();
        let segments = pattern
            .split('/')
            .map(|part| globset::Glob::new(part).map(|glob| glob.compile_matcher()))
            .collect::<Result<_, _>>()
            .unwrap_or_default();
        Some(Self { full, segments })
    }

    fn matches(&self, relative: &Path, exhaustive: bool) -> bool {
        self.full.is_match(relative)
            && (exhaustive
                || !relative
                    .iter()
                    .any(|part| part.as_encoded_bytes().starts_with(b"."))
                || self.matches_hidden(relative))
    }

    // Track reachable path prefixes so ** can consume zero or more visible
    // components without shifting the dot check onto the wrong segment.
    fn matches_hidden(&self, relative: &Path) -> bool {
        let parts: Vec<_> = relative.iter().collect();
        let mut reachable = vec![false; parts.len() + 1];
        reachable[0] = true;
        for segment in &self.segments {
            let pattern = segment.glob().glob();
            if pattern == "**" {
                for (i, part) in parts.iter().enumerate() {
                    reachable[i + 1] |= reachable[i] && !part.as_encoded_bytes().starts_with(b".");
                }
            } else {
                for (i, part) in parts.iter().enumerate().rev() {
                    reachable[i + 1] = reachable[i]
                        && (pattern.starts_with('.') || !part.as_encoded_bytes().starts_with(b"."))
                        && segment.is_match(part);
                }
                reachable[0] = false;
            }
        }
        reachable[parts.len()]
    }
}
