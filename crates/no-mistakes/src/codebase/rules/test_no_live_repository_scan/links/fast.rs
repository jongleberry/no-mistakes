//! Fast-glob filters directories separately from the files it returns.
//! Globby also starts a separate fast-glob walk to find ignore files.
use super::{ArgumentValue, PathOrigin};
use serde_json::Value;

#[derive(Default)]
pub(super) struct Fast {
    pub(super) bypass: bool,
    deep: Option<f64>,
    ignored: Vec<Vec<String>>,
    discovery: Vec<Vec<String>>,
}

impl Fast {
    pub(super) fn new(options: Option<&ArgumentValue>, globby: bool, bypass: bool) -> Self {
        let mut walk = Self {
            bypass,
            ..Self::default()
        };
        let Some(ArgumentValue::Object(map)) = options else {
            return walk;
        };
        if let Some(ArgumentValue::Scalar(Value::Number(depth))) = map.get("deep") {
            walk.deep = depth.as_f64();
        }
        if let Some(ArgumentValue::Array(ignored)) = map.get("ignore") {
            for item in ignored {
                if let ArgumentValue::Scalar(Value::String(text)) = item {
                    let dir = text.strip_suffix("/**").unwrap_or(text);
                    if !dir.is_empty()
                        && !dir.contains(['*', '?'])
                        && PathOrigin::is_simple_glob(dir)
                    {
                        let path = PathOrigin::literal(dir);
                        if !path.dynamic && !path.segments.is_empty() && !dir.starts_with('/') {
                            walk.ignored.push(path.segments);
                        }
                    }
                }
            }
        }
        if globby {
            if matches!(
                map.get("gitignore"),
                Some(ArgumentValue::Scalar(Value::Bool(true)))
            ) {
                walk.discovery.push(vec!["**".into(), ".gitignore".into()]);
            }
            if let Some(files) = map.get("ignoreFiles") {
                walk.add_files(files);
            }
        }
        walk
    }

    fn add_files(&mut self, files: &ArgumentValue) {
        match files {
            ArgumentValue::Array(items) => {
                for item in items {
                    self.add_files(item);
                }
            }
            ArgumentValue::Scalar(Value::String(text))
                if !text.is_empty() && !text.starts_with('!') =>
            {
                let path = PathOrigin::literal(text);
                if path.dynamic || !PathOrigin::is_simple_glob(text) || text.starts_with('/') {
                    self.discovery.push(vec!["**".into()]);
                } else {
                    self.discovery.push(path.segments);
                }
            }
            _ => {}
        }
    }

    pub(super) fn allows(&self, tail: &[String], relative: Option<&[String]>) -> bool {
        self.deep.is_none_or(|depth| (tail.len() as f64) < depth)
            && relative.is_none_or(|path| !self.ignored.iter().any(|dir| path.starts_with(dir)))
    }

    pub(super) fn discovers(&self, cwd: &[String], links: &[Vec<String>]) -> bool {
        self.discovery.iter().any(|pattern| {
            let fixed = pattern
                .iter()
                .take_while(|part| !part.contains(['*', '?']))
                .count();
            let base = &pattern[..fixed.min(pattern.len().saturating_sub(1))];
            links.iter().any(|link| {
                if cwd.starts_with(link) {
                    return true;
                }
                let Some(relative) = link.strip_prefix(cwd) else {
                    return false;
                };
                if base.starts_with(relative) {
                    return true;
                }
                let Some(tail) = relative.strip_prefix(base) else {
                    return false;
                };
                fixed < pattern.len()
                    && self.allows(tail, Some(relative))
                    && !tail.iter().any(|dir| {
                        matches!(
                            dir.as_str(),
                            "node_modules" | "flow-typed" | "coverage" | ".git"
                        )
                    })
                    && may_descend(&pattern[fixed..], tail, false)
            })
        })
    }
}

// A globstar can consume any number of directories. Only rule out a
// discovered link when a simple component before it cannot match.
pub(super) fn may_descend(pattern: &[String], tail: &[String], expands: bool) -> bool {
    for (index, name) in tail.iter().enumerate() {
        let Some(part) = pattern.get(index) else {
            return expands;
        };
        if part == "**" || !part.is_ascii() || !name.is_ascii() || !PathOrigin::is_simple_glob(part)
        {
            return true;
        }
        if index + 1 == pattern.len() && !expands {
            return false;
        }
        let Ok(glob) = globset::GlobBuilder::new(part)
            .case_insensitive(true)
            .build()
        else {
            return true;
        };
        if !glob.compile_matcher().is_match(name) {
            return false;
        }
    }
    true
}
