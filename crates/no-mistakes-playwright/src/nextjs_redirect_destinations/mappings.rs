//! Exact local destinations of unconditionally returned Next config rules.
use super::static_values::{Environment, Evaluator, Value};
use oxc_ast::ast::Program;
use std::collections::BTreeMap;
mod candidates;
mod capture;
mod config;
mod export;
mod resolve;
mod shadow;
#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Phase {
    Redirect,
    Before,
    After,
    Fallback,
}

#[derive(Default, Debug, Clone)]
pub struct Mappings {
    pub mount: String,
    rules: std::sync::Arc<[Rule]>,
    pub path: std::path::PathBuf,
    pub entries: BTreeMap<String, (String, Phase)>,
    pub incomplete: bool,
}

impl Mappings {
    pub fn is_empty(&self) -> bool {
        self.mount.is_empty() && !self.has_rules() && !self.incomplete
    }
}

mod extensions;
pub use extensions::accepts_page_extension;

pub fn collect(path: &std::path::Path, program: Option<&Program<'_>>) -> Mappings {
    let path = path.to_owned();
    let Some((mount, ordered)) = program.and_then(config::rules) else {
        return Mappings {
            path,
            incomplete: true,
            ..Default::default()
        };
    };
    let mut links = BTreeMap::new();
    let mut mappings = BTreeMap::new();
    for (index, rule) in ordered.iter().enumerate() {
        let (Some(source), Some(destination)) = (&rule.source, &rule.destination) else {
            continue;
        };
        if !literal_path(source) || !literal_path(destination) {
            continue;
        }
        let source = crate::matcher::reference_path(source);
        let destination = crate::matcher::reference_path(destination);
        let browser_target = format!("{mount}{destination}");
        if ordered[..index]
            .iter()
            .any(|prior| prior.could_match(source))
        {
            continue;
        }
        if ordered
            .iter()
            .any(|next| next.follows(rule.phase, &browser_target))
        {
            if rule.phase == Phase::Redirect {
                links.insert(
                    source.to_ascii_lowercase(),
                    crate::matcher::reference_path(&browser_target).to_ascii_lowercase(),
                );
            }
            continue;
        }
        mappings.insert(
            source.to_ascii_lowercase(),
            (destination.to_owned(), rule.phase),
        );
    }
    resolve_chains(&mut mappings, links);
    Mappings {
        path,
        incomplete: mappings.len() + ordered.iter().filter(|r| r.capture.is_some()).count()
            != ordered.len(),
        rules: ordered.into(),
        mount,
        entries: mappings,
    }
}

#[derive(Debug)]
struct Rule {
    opt_out: bool,
    capture: Option<capture::Capture>,
    conditional: bool,
    source: Option<String>,
    // A conditional destination can keep a page reachable without proving a visit.
    declared_destination: Option<String>,
    destination: Option<String>,
    phase: Phase,
}

impl Rule {
    fn read(rule: &Value, phase: Phase) -> Self {
        let mut result = Self {
            conditional: false,
            source: None,
            opt_out: false,
            capture: None,
            declared_destination: None,
            destination: None,
            phase,
        };
        if let Value::Object(fields, true, _) = rule {
            result.conditional = fields.contains_key("has") || fields.contains_key("missing");
            if let Some((Value::String(source), _)) = fields.get("source") {
                result.source = Some(source.clone());
            }
            result.opt_out = matches!(fields.get("basePath"), Some((Value::False, _)));
            if let Some((Value::String(destination), _)) = fields.get("destination") {
                result.declared_destination = Some(destination.clone());
            }
            if fields.keys().all(|key| {
                matches!(key.as_str(), "source" | "destination" | "permanent")
                    || (key == "basePath" && result.opt_out)
            }) {
                result.destination.clone_from(&result.declared_destination);
            }
        }
        result
    }

    fn could_match(&self, path: &str) -> bool {
        let path = crate::matcher::reference_path(path);
        let Some(pattern) = &self.source else {
            return true;
        };
        if literal_path(pattern) {
            return crate::matcher::reference_path(pattern).eq_ignore_ascii_case(path);
        }
        candidates::compatible(pattern, path)
    }
}

fn literal_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')
}

fn literal_path(path: &str) -> bool {
    path.starts_with('/')
        && !path.contains("//")
        && path.bytes().all(|c| c == b'/' || literal_byte(c))
}

// A redirect restarts routing. Link only literal redirects that survived
// precedence checks, then propagate terminal destinations back to their aliases.
// A cycle or an uncertain hop has no terminal entry to propagate.
fn resolve_chains(
    entries: &mut BTreeMap<String, (String, Phase)>,
    mut links: BTreeMap<String, String>,
) {
    while let Some((source, mut next)) = links.pop_first() {
        let mut pending = vec![source];
        while let Some(target) = links.remove(&next) {
            pending.push(next);
            next = target;
        }
        if let Some((target, Phase::Redirect)) = entries.get(&next).cloned() {
            for key in pending {
                entries.insert(key, (target.clone(), Phase::Redirect));
            }
        }
    }
}
