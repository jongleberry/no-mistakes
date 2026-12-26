//! A bounded subset of Next's path-to-regexp syntax. Never run arbitrary
//! JavaScript constraints as Rust regexes: their semantics differ.
use super::{literal_byte, literal_path};
use regex::Regex;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub(super) struct Capture {
    pattern: Regex,
    parts: Vec<Part>,
}

#[derive(Clone, Debug)]
enum Part {
    Literal(String),
    Group(usize, bool),
}

fn parameter(segment: &str) -> Option<(&str, &str)> {
    let text = segment.strip_prefix(':')?;
    let end = text
        .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .unwrap_or(text.len());
    (end > 0).then(|| text.split_at(end))
}

impl Capture {
    pub(super) fn compile(source: &str, destination: &str) -> Option<Self> {
        let mut names = BTreeMap::new();
        let mut pattern = String::from("(?i)^");
        let mut segments = source.strip_prefix('/')?.split('/').peekable();
        while let Some(segment) = segments.next() {
            if !segment.is_empty() && segment.bytes().all(literal_byte) {
                pattern.push('/');
                pattern.push_str(segment);
                continue;
            }
            let (name, modifier) = parameter(segment)?;
            let repeated = matches!(modifier, "*" | "+");
            if names.insert(name, (names.len() + 1, repeated)).is_some() {
                return None;
            }
            pattern.push_str(match modifier {
                "" => "/([^/]+)",
                r"(\d+)" | "([0-9]+)" => "/([0-9]+)",
                "?" if segments.peek().is_none() => "(?:/([^/]+))?",
                "*" if segments.peek().is_none() => "(?:/(.+))?",
                "+" if segments.peek().is_none() => "/(.+)",
                _ => return None,
            });
        }
        if names.is_empty() {
            return None;
        }
        pattern.push('$');
        let mut parts = Vec::new();
        for segment in destination.strip_prefix('/')?.split('/') {
            if segment.is_empty() && destination == "/" {
                break;
            }
            if !segment.is_empty() && segment.bytes().all(literal_byte) {
                parts.push(Part::Literal(segment.to_owned()));
            } else {
                let (name, modifier) = parameter(segment)?;
                let &(index, repeated) = names.get(name)?;
                if !matches!(modifier, "" | "*" | "+")
                    || (repeated && !matches!(modifier, "*" | "+"))
                {
                    return None;
                }
                parts.push(Part::Group(index, modifier == "*"));
            }
        }
        Some(Self {
            pattern: Regex::new(&pattern).ok()?,
            parts,
        })
    }

    pub(super) fn target(&self, path: &str) -> Result<Option<String>, ()> {
        // The source shape already matched. A placeholder could satisfy a
        // numeric constraint even though its spelling does not.
        if path.contains("${") {
            return Err(());
        }
        let Some(groups) = self.pattern.captures(path.trim_end_matches('/')) else {
            return Ok(None);
        };
        if !literal_path(path) {
            return Err(());
        }
        let mut result = String::new();
        for part in &self.parts {
            let value = match part {
                Part::Literal(value) => value.as_str(),
                Part::Group(index, optional) => match groups.get(*index) {
                    Some(value) => value.as_str(),
                    None if *optional => continue,
                    None => return Err(()),
                },
            };
            if result.len() + value.len() > 65536 {
                return Err(());
            }
            result.push('/');
            result.push_str(value);
        }
        if result.is_empty() {
            result.push('/');
        }
        Ok(Some(result))
    }
}
