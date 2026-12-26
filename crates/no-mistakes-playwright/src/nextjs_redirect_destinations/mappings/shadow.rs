use super::{literal_path, Mappings, Phase, Rule};

impl Mappings {
    pub fn shadows_page(&self, page: &str) -> bool {
        self.shadows_page_with(page, |_, _| false)
    }

    pub fn shadows_page_with(&self, page: &str, intercepted: impl Fn(Phase, &str) -> bool) -> bool {
        let browser = format!("{}{}", self.mount, page);
        let browser = crate::matcher::reference_path(&browser);
        // A rewrite after the redirect phase can still serve the page.
        if self.rules.iter().enumerate().any(|(index, rule)| {
            rule.phase != Phase::Redirect
                && rule
                    .declared_destination
                    .as_deref()
                    .is_none_or(|target| overlaps(target, page))
                && !rule.source.as_deref().is_some_and(|source| {
                    (literal_path(source)
                        || (rule.phase == Phase::Fallback && rule.capture.is_some()))
                        && intercepted(rule.phase, source)
                })
                && !self.earlier_rule_intercepts(index, rule)
                && !self.later_rewrite_intercepts(index, rule, browser)
        }) {
            return false;
        }
        self.rules.iter().any(|rule| {
            matches!(rule.phase, Phase::Redirect | Phase::Before) && Self::hides(rule, browser)
        })
    }

    // Next continues through beforeFiles after a match. A later rewrite
    // can own the entire page or just the incoming subset of its URLs.
    fn later_rewrite_intercepts(&self, index: usize, incoming: &Rule, browser: &str) -> bool {
        if incoming.phase != Phase::Before {
            return false;
        }
        let target = incoming
            .declared_destination
            .as_deref()
            .filter(|target| !target.contains(['*', '+', '?']))
            .map(|target| format!("{}{target}", self.mount));
        self.rules[index + 1..].iter().any(|next| {
            next.phase == Phase::Before
                && (Self::hides(next, browser)
                    || target
                        .as_deref()
                        .is_some_and(|path| Self::hides(next, path)))
        })
    }

    fn hides(rule: &Rule, browser: &str) -> bool {
        !rule.conditional
            && rule.source.as_deref().is_some_and(|source| {
                if literal_path(source) {
                    crate::matcher::reference_path(source).eq_ignore_ascii_case(browser)
                } else {
                    rule.capture.is_some() && covers(source, browser)
                }
            })
    }

    fn earlier_rule_intercepts(&self, index: usize, rewrite: &Rule) -> bool {
        let Some(source) = rewrite.source.as_deref() else {
            return false;
        };
        // Walk backwards: a rewrite can restore a path consumed by a
        // redirect or an earlier beforeFiles rule. The last change wins.
        for rule in self.rules[..index].iter().rev() {
            if rule.phase != Phase::Redirect
                && rule.declared_destination.as_deref().is_none_or(|target| {
                    self.local(source)
                        .is_none_or(|local| overlaps(target, local))
                })
            {
                return false;
            }
            if matches!(rule.phase, Phase::Redirect | Phase::Before)
                && !rule.conditional
                && rule.source.as_deref().is_some_and(|pattern| {
                    pattern.eq_ignore_ascii_case(source)
                        || (rule.capture.is_some()
                            && !source.contains(['*', '+', '?'])
                            && covers(pattern, source))
                })
            {
                return true;
            }
        }
        false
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

fn overlaps(target: &str, page: &str) -> bool {
    target.starts_with('/')
        && !target.starts_with("//")
        && super::candidates::compatible(crate::matcher::reference_path(target), page)
}
