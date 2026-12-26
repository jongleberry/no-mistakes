use super::{capture::Capture, Mappings, Phase, Rule};

impl Rule {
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

    /// Partial navigations can still depend on a capture-only config. A
    /// literal segment before the first unknown can rule out the source.
    pub fn possible_capture(&self, url: Option<&str>) -> bool {
        self.rules
            .iter()
            .filter(|rule| rule.capture.is_some())
            .filter_map(|rule| rule.source.as_deref())
            .any(|source| {
                url.is_none_or(|path| {
                    let mut parts = source.split('/');
                    for segment in path.split('/') {
                        if segment.contains("${") {
                            return true;
                        }
                        let Some(part) = parts.next() else {
                            return false;
                        };
                        if part.starts_with(':') {
                            return true;
                        }
                        if !part.eq_ignore_ascii_case(segment) {
                            return false;
                        }
                    }
                    true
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
                    let chained = self.rules.iter().any(|next| next.could_match(&browser));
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
