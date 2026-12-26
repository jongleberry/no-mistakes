use super::{capture::Capture, Mappings, Phase, Rule};

impl Rule {
    pub(super) fn follows(&self, phase: Phase, path: &str) -> bool {
        (phase == Phase::Redirect || self.phase != Phase::Redirect) && self.could_match(path)
    }

    pub(super) fn prepare(&mut self, mount: &str) {
        let Some(source) = &mut self.source else {
            return;
        };
        if self.opt_out {
            // Next requires an external destination for opted-out rewrites.
            // An opted-out redirect must explicitly target this app's mount.
            self.destination = self.destination.take().and_then(|path| {
                if self.phase != Phase::Redirect {
                    return None;
                }
                let local = path.strip_prefix(mount)?;
                if local.is_empty() {
                    return Some("/".into());
                }
                local.starts_with('/').then(|| local.to_owned())
            });
        } else if source.starts_with('/') {
            source.insert_str(0, mount);
        }
        if let Some(destination) = &self.destination {
            self.capture = Capture::compile(source, destination);
        }
    }
}

impl Mappings {
    pub fn has_rules(&self) -> bool {
        !self.rules.is_empty()
    }

    pub fn shadows_page(&self, page: &str) -> bool {
        // A rewrite after the redirect phase can still serve the page.
        if self.rules.iter().enumerate().any(|(index, rule)| {
            rule.phase != Phase::Redirect
                && rule
                    .destination
                    .as_deref()
                    .is_none_or(|target| overlaps(target, page))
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
                    if super::literal_path(source) {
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

    /// A matched source with no target remains a possible config dependency.
    pub fn resolve(&self, path: &str) -> Option<(Phase, Option<String>)> {
        if self.rules.is_empty() {
            return None;
        }
        let key = path.to_ascii_lowercase();
        if let Some((destination, phase)) = self.entries.get(&key) {
            return Some((*phase, Some(destination.clone())));
        }
        let mut conditional_match = false;
        for rule in self.rules.iter() {
            if !rule.could_match(path) {
                continue;
            }
            // A condition can fail and leave the filesystem page reachable,
            // but a later matching capture cannot prove its destination.
            if rule.conditional {
                conditional_match = true;
                continue;
            }
            let Some(capture) = &rule.capture else {
                return Some((rule.phase, None));
            };
            match capture.target(path) {
                Ok(None) => continue,
                Err(()) => return Some((rule.phase, None)),
                Ok(Some(target)) => {
                    let browser = format!("{}{target}", self.mount);
                    let chained = self
                        .rules
                        .iter()
                        .any(|next| next.follows(rule.phase, &browser));
                    return Some((
                        rule.phase,
                        (!conditional_match && !chained).then_some(target),
                    ));
                }
            }
        }
        None
    }

    pub fn local<'a>(&self, path: &'a str) -> Option<&'a str> {
        match path.strip_prefix(&self.mount) {
            Some("") => Some("/"),
            Some(local) if local.starts_with('/') => Some(local),
            _ => None,
        }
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
