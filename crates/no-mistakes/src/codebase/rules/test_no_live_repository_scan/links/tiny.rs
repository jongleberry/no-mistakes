//! Tinyglobby starts one crawl at the common directory of the positive patterns.
//! The crawler opens that root directly and filters discovered entries before descent.
use super::{ArgumentValue, PathOrigin};
use globset::{GlobBuilder, GlobMatcher};
use serde_json::Value;

#[derive(Default)]
pub(super) struct Crawl {
    root: Vec<String>,
    nocase: bool,
    dot: bool,
    deep: Option<usize>,
    ignores: Vec<GlobMatcher>,
}

fn base(scan: &PathOrigin) -> &[String] {
    let parts = &scan.segments[scan
        .glob_cwd_len
        .unwrap_or_default()
        .min(scan.segments.len())..];
    let trailing = parts.last().is_some_and(|part| part == "**");
    let limit = parts.len().saturating_sub(if trailing { 2 } else { 1 });
    let fixed = parts[..limit]
        .iter()
        .take_while(|part| !part.contains(['*', '?']))
        .count();
    &parts[..fixed]
}

impl Crawl {
    pub(super) fn new(pattern: &PathOrigin, options: Option<&ArgumentValue>) -> Self {
        let mut crawl = Self::default();
        let mut roots = pattern.atoms().iter().map(base);
        if let Some(first) = roots.next() {
            crawl.root = first.to_vec();
            for other in roots {
                let common = crawl
                    .root
                    .iter()
                    .zip(other)
                    .take_while(|(a, b)| a == b)
                    .count();
                crawl.root.truncate(common);
            }
        }
        let Some(ArgumentValue::Object(map)) = options else {
            return crawl;
        };
        crawl.nocase = matches!(
            map.get("caseSensitiveMatch"),
            Some(ArgumentValue::Scalar(Value::Bool(false)))
        );
        crawl.dot = matches!(
            map.get("dot"),
            Some(ArgumentValue::Scalar(Value::Bool(true)))
        );
        if let Some(ArgumentValue::Scalar(Value::Number(depth))) = map.get("deep") {
            crawl.deep = depth.as_f64().map(|n| n.round() as usize);
        }
        if let Some(ArgumentValue::Array(values)) = map.get("ignore") {
            for value in values {
                if let ArgumentValue::Scalar(Value::String(pattern)) = value {
                    let pattern = pattern.trim_start_matches("./");
                    let pattern = pattern.strip_suffix("/**").unwrap_or(pattern);
                    if let Some(matcher) = crawl.matcher(pattern) {
                        crawl.ignores.push(matcher);
                    }
                }
            }
        }
        crawl
    }

    fn matcher(&self, pattern: &str) -> Option<GlobMatcher> {
        GlobBuilder::new(pattern)
            .literal_separator(true)
            .case_insensitive(self.nocase)
            .build()
            .ok()
            .map(|glob| glob.compile_matcher())
    }

    pub(super) fn reaches(
        &self,
        cwd: &[String],
        pattern: &[String],
        links: &[Vec<String>],
        follows: bool,
        expands: bool,
    ) -> bool {
        let depth = self.deep.unwrap_or(usize::MAX);
        if self.root.len() > depth {
            return false;
        }
        let mut root = cwd.to_vec();
        root.extend_from_slice(&self.root);
        links.iter().any(|link| {
            if root.starts_with(link) {
                return true;
            }
            let Some(tail) = link.strip_prefix(root.as_slice()).filter(|_| follows) else {
                return false;
            };
            let relative = &link[cwd.len()..];
            if relative.len() > depth || !self.matches(pattern, relative, expands) {
                return false;
            }
            (1..=tail.len()).all(|n| {
                let path = relative[..self.root.len() + n].join("/");
                !self.ignores.iter().any(|ignore| ignore.is_match(&path))
            })
        })
    }

    fn matches(&self, pattern: &[String], relative: &[String], expands: bool) -> bool {
        for (index, name) in relative.iter().enumerate() {
            let Some(part) = pattern.get(index) else {
                return expands
                    && !pattern.last().is_some_and(|part| part.ends_with('*'))
                    && (self.dot || !name.starts_with('.'));
            };
            if !self.dot && name.starts_with('.') && !part.starts_with('.') {
                return false;
            }
            if part == "**" {
                return true;
            }
            if !self.matcher(part).is_some_and(|glob| glob.is_match(name)) {
                return false;
            }
        }
        true
    }
}
