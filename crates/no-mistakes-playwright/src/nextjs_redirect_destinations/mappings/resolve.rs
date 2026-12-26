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
        if self.rules.iter().any(|rule| {
            rule.phase != Phase::Redirect
                && rule
                    .destination
                    .as_deref()
                    .is_none_or(|target| overlaps(target, page))
        }) {
            return false;
        }
        let browser = format!("{}{}", self.mount, page);
        let browser = crate::matcher::reference_path(&browser);
        if matches!(
            self.entries.get(&browser.to_ascii_lowercase()),
            Some((_, Phase::Redirect))
        ) {
            return true;
        }
        self.rules.iter().any(|rule| {
            rule.phase == Phase::Redirect
                && rule.capture.is_some()
                && rule
                    .source
                    .as_deref()
                    .is_some_and(|source| covers(source, browser))
        })
    }

    pub fn possible_capture(&self, url: Option<&str>) -> bool {
        self.capture_targets(url).next().is_some()
    }

    pub(crate) fn capture_targets<'a>(
        &'a self,
        url: Option<&'a str>,
    ) -> impl Iterator<Item = &'a str> {
        self.rules.iter().filter_map(move |rule| {
            rule.capture.as_ref()?;
            let source = rule.source.as_deref()?;
            if url.is_some_and(|path| !possible(source, path)) {
                return None;
            }
            rule.destination.as_deref()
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
        for rule in self.rules.iter() {
            if !rule.could_match(path) {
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
                    return Some((rule.phase, (!chained).then_some(target)));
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

// Compare only the known prefix when a visit contains interpolations.
fn possible(source: &str, path: &str) -> bool {
    source
        .split('/')
        .zip(path.split('/'))
        .take_while(|(part, segment)| !part.starts_with(':') && !segment.contains("${"))
        .all(|(part, segment)| part.eq_ignore_ascii_case(segment))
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
