use super::{literal_path, Mappings, Phase, Rule};

impl Mappings {
    pub fn shadows_page(&self, page: &str) -> bool {
        self.shadows_page_with(page, |_, _| false)
    }

    pub fn shadows_page_with(&self, page: &str, intercepted: impl Fn(Phase, &str) -> bool) -> bool {
        // A rewrite after the redirect phase can still serve the page.
        if self.rules.iter().enumerate().any(|(index, rule)| {
            rule.phase != Phase::Redirect
                && rule
                    .destination
                    .as_deref()
                    .is_none_or(|target| overlaps(target, page))
                && !rule.source.as_deref().is_some_and(|source| {
                    (literal_path(source)
                        || (rule.phase == Phase::Fallback && rule.capture.is_some()))
                        && intercepted(rule.phase, source)
                })
                && !self.redirect_intercepts(index, rule)
        }) {
            return false;
        }
        let browser = format!("{}{}", self.mount, page);
        let browser = crate::matcher::reference_path(&browser);
        // Only unconditional rules before filesystem routing can hide a page.
        self.rules.iter().any(|rule| {
            !rule.conditional
                && matches!(rule.phase, Phase::Redirect | Phase::Before)
                && rule.source.as_deref().is_some_and(|source| {
                    if literal_path(source) {
                        crate::matcher::reference_path(source).eq_ignore_ascii_case(browser)
                    } else {
                        rule.capture.is_some() && covers(source, browser)
                    }
                })
        })
    }

    fn redirect_intercepts(&self, index: usize, rewrite: &Rule) -> bool {
        let Some(source) = rewrite.source.as_deref() else {
            return false;
        };
        let earlier = &self.rules[..index];
        // A prior rewrite can enter this source after the redirect phase.
        if earlier.iter().any(|rule| {
            rule.phase != Phase::Redirect
                && rule.destination.as_deref().is_none_or(|target| {
                    self.local(source)
                        .is_none_or(|local| overlaps(target, local))
                })
        }) {
            return false;
        }
        earlier.iter().any(|rule| {
            rule.phase == Phase::Redirect
                && !rule.conditional
                && rule.source.as_deref().is_some_and(|pattern| {
                    pattern.eq_ignore_ascii_case(source)
                        || (rule.capture.is_some()
                            && !source.contains(['*', '+', '?'])
                            && covers(pattern, source))
                })
        })
    }
}

// A sample URL cannot prove a redirect owns every value of a dynamic page.
// Only unconstrained parameters cover a whole dynamic segment.
fn covers(source: &str, page: &str) -> bool {
    let mut segments = crate::matcher::pattern_segments(page)
        .into_iter()
        .peekable();
    for part in crate::matcher::pattern_segments(source) {
        if let Some(name) = part.strip_prefix(':') {
            if name.ends_with('*') {
                return true;
            }
            if name.ends_with('+') {
                return segments.peek().is_some_and(|s| *s != "**");
            }
            let Some(segment) = segments.next() else {
                return name.ends_with('?');
            };
            if matches!(segment, "*" | "**") {
                return false;
            }
            if name.contains('(') && !segment.bytes().all(|b| b.is_ascii_digit()) {
                return false;
            }
        } else if !segments
            .next()
            .is_some_and(|value| value.eq_ignore_ascii_case(part))
        {
            return false;
        }
    }
    segments.next().is_none()
}

// Literal mismatches before a capture prove disjointness.
fn overlaps(target: &str, page: &str) -> bool {
    if !target.starts_with('/') {
        return false;
    }
    let mut route = crate::matcher::pattern_segments(page).into_iter();
    for part in crate::matcher::pattern_segments(target) {
        if part.starts_with(':') {
            return true;
        }
        let Some(segment) = route.next() else {
            return false;
        };
        if matches!(segment, "*" | "**") {
            return true;
        }
        if !segment.starts_with(':') && part != segment {
            return false;
        }
    }
    matches!(route.next(), None | Some("**"))
}
