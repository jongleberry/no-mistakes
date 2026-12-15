//! Tinyglobby starts one crawl at the common directory of the positive patterns.
//! The crawler opens that root directly and filters discovered entries before descent.
use no_mistakes_ts_facts::module_facts::arguments::{ArgumentValue, PathOrigin};
#[path = "coordinate.rs"]
mod coordinate;
use globset::{GlobBuilder, GlobMatcher};
use serde_json::Value;

#[derive(Default)]
pub struct Crawl {
    pub frame: coordinate::Frame,
    root: Vec<String>,
    no_globstar: bool,
    nocase: bool,
    dot: bool,
    deep: Option<usize>,
    ignores: Vec<GlobMatcher>,
}

impl Crawl {
    pub fn new(
        pattern: &PathOrigin,
        options: Option<&ArgumentValue>,
        cwd: Option<&PathOrigin>,
    ) -> Self {
        let frame = coordinate::Frame::new(cwd);
        let mut crawl = Self {
            root: frame.common(pattern),
            frame,
            ..Self::default()
        };
        let Some(ArgumentValue::Object(map)) = options else {
            crawl.dot = options.is_some();
            crawl.nocase = options.is_some();
            return crawl;
        };
        crawl.nocase = !matches!(
            map.get("caseSensitiveMatch"),
            None | Some(ArgumentValue::Scalar(Value::Bool(true)))
        );
        crawl.no_globstar = matches!(
            map.get("globstar"),
            Some(ArgumentValue::Scalar(Value::Bool(false)))
        );
        crawl.dot = !matches!(
            map.get("dot"),
            None | Some(ArgumentValue::Scalar(Value::Bool(false)))
        );
        if let Some(ArgumentValue::Scalar(Value::Number(depth))) = map.get("deep") {
            crawl.deep = depth.as_f64().map(|n| n.round() as usize);
        }
        // An uncertain flag can widen inclusion without widening ignores.
        if ["dot", "caseSensitiveMatch"]
            .iter()
            .any(|key| matches!(map.get(*key), Some(ArgumentValue::Unknown)))
        {
            return crawl;
        }
        if let Some(ArgumentValue::Array(values)) = map.get("ignore") {
            for value in values {
                if let ArgumentValue::Scalar(Value::String(pattern)) = value {
                    let pattern = pattern.trim_start_matches("./");
                    // Unsupported syntax cannot certify an exclusion. With globstar
                    // disabled, a trailing pair of stars cannot match the parent.
                    if !PathOrigin::is_simple_glob(pattern)
                        || crawl.no_globstar && pattern.contains("**")
                    {
                        continue;
                    }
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

    pub fn reaches(
        &self,
        cwd: &[String],
        pattern: &[String],
        links: &[Vec<String>],
        follows: bool,
        expands: bool,
        comparable: bool,
    ) -> bool {
        let depth = self.deep.filter(|_| comparable).unwrap_or(usize::MAX);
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
                let parts = &relative[..self.root.len() + n];
                if !comparable || self.ignores.is_empty() {
                    return true;
                }
                let path = parts.join("/");
                !self.ignores.iter().any(|ignore| {
                    let exact = ignore.glob().glob();
                    if !self.dot
                        && parts.iter().any(|part| part.starts_with('.'))
                        && exact.contains("**")
                    {
                        return false;
                    }
                    if !self.dot
                        && !exact.contains("**")
                        && parts
                            .iter()
                            .zip(exact.split('/'))
                            .any(|(part, glob)| part.starts_with('.') && !glob.starts_with('.'))
                    {
                        return false;
                    }
                    ignore.is_match(&path)
                })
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
            if part == "**" && !self.no_globstar {
                return true;
            }
            if !self.matcher(part).is_some_and(|glob| glob.is_match(name)) {
                return false;
            }
        }
        true
    }
}
