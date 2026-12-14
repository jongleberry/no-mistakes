use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};

/// Normalize `./`, duplicate `/`, and literal `..` segments in a glob pattern.
pub fn normalize_glob(pattern: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in pattern.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                let mut literal_parent = false;
                if let Some(parent) = parts.last() {
                    literal_parent = true;
                    for ch in parent.chars() {
                        if matches!(ch, '*' | '?' | '[' | ']' | '{' | '}' | '\\') {
                            literal_parent = false;
                            break;
                        }
                    }
                }
                if literal_parent {
                    parts.pop();
                } else {
                    parts.push(part);
                }
            }
            _ => parts.push(part),
        }
    }
    parts.join("/")
}

/// Compile normalized glob patterns into a `GlobSet`, returning `None` for empty slices.
pub fn build_globset(patterns: &[String]) -> Result<Option<GlobSet>> {
    if patterns.is_empty() {
        return Ok(None);
    }
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let pattern = normalize_glob(pattern);
        builder.add(Glob::new(&pattern)?);
    }
    Ok(Some(builder.build()?))
}
