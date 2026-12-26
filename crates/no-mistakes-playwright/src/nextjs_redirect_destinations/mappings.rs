//! Exact local destinations of unconditionally returned Next config rules.
use super::static_values::{Environment, Evaluator, Value};
use oxc_ast::ast::Program;
use std::collections::BTreeMap;
mod config;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Phase {
    Redirect,
    Before,
    After,
    Fallback,
}

#[derive(Default, Debug, Clone)]
pub struct Mappings {
    pub path: std::path::PathBuf,
    pub entries: BTreeMap<String, (String, Phase)>,
    pub incomplete: bool,
    pub unresolved: BTreeMap<String, Phase>,
}

impl Mappings {
    /// A single literal cannot hide a whole dynamic route. Only an exact page
    /// shadowed before filesystem routing loses its coverage obligation.
    pub fn shadows_page(&self, pattern: &str) -> bool {
        let key = pattern.to_ascii_lowercase();
        matches!(
            self.entries
                .get(&key)
                .map(|(_, phase)| phase)
                .or_else(|| self.unresolved.get(&key)),
            Some(Phase::Redirect | Phase::Before)
        )
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty() && !self.incomplete
    }
}

pub fn collect(path: &std::path::Path, program: Option<&Program<'_>>) -> Mappings {
    let path = path.to_owned();
    let Some(ordered) = program.and_then(config::rules) else {
        return Mappings {
            path,
            incomplete: true,
            ..Default::default()
        };
    };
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
        // An earlier rule can shadow the source. A second hop can change
        // the destination, so exclude only the aliases involved in a chain.
        if ordered[..index]
            .iter()
            .any(|prior| prior.could_match(source))
            || ordered.iter().any(|next| next.could_match(destination))
        {
            continue;
        }
        mappings.insert(
            source.to_ascii_lowercase(),
            (destination.to_owned(), rule.phase),
        );
    }
    // Do not credit a filesystem page for a known alias with an unknown target.
    let mut unresolved = BTreeMap::new();
    for rule in &ordered {
        // If a request condition fails, routing continues at the source URL.
        // Keep the rule in ordered for shadowing and the incomplete warning.
        if rule.conditional {
            continue;
        }
        if let Some(source) = rule.source.as_deref().filter(|s| literal_path(s)) {
            let key = crate::matcher::reference_path(source).to_ascii_lowercase();
            if !mappings.contains_key(&key) {
                unresolved.entry(key).or_insert(rule.phase);
            }
        }
    }
    Mappings {
        path,
        incomplete: mappings.len() != ordered.len(),
        entries: mappings,
        unresolved,
    }
}

struct Rule {
    conditional: bool,
    source: Option<String>,
    destination: Option<String>,
    phase: Phase,
}

impl Rule {
    fn read(rule: &Value, phase: Phase) -> Self {
        let mut result = Self {
            conditional: false,
            source: None,
            destination: None,
            phase,
        };
        if let Value::Object(fields, true, _) = rule {
            result.conditional = fields.contains_key("has") || fields.contains_key("missing");
            if let Some((Value::String(source), _)) = fields.get("source") {
                result.source = Some(source.clone());
            }
            if fields
                .keys()
                .all(|key| matches!(key.as_str(), "source" | "destination" | "permanent"))
            {
                if let Some((Value::String(destination), _)) = fields.get("destination") {
                    result.destination = Some(destination.clone());
                }
            }
        }
        result
    }

    fn could_match(&self, path: &str) -> bool {
        let Some(pattern) = &self.source else {
            return true;
        };
        if literal_path(pattern) {
            return crate::matcher::reference_path(pattern).eq_ignore_ascii_case(path);
        }
        // Only complete literal segments before the pattern can prove
        // disjointness. An optional capture can consume zero segments.
        let mut segments = path.split('/');
        for part in pattern.split('/') {
            if !part.bytes().all(literal_byte) {
                return true;
            }
            if !segments
                .next()
                .is_some_and(|segment| part.eq_ignore_ascii_case(segment))
            {
                return false;
            }
        }
        true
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
