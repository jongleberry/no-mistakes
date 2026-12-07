use super::{ConfigPath, OptionLocation, Segment};
use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};
use std::fmt::Display;

pub fn option(key: &str) -> ConfigPath {
    ConfigPath::default().key("options").key(key)
}

pub fn invalid(rule: &str, path: ConfigPath, detail: impl Display) -> anyhow::Error {
    let mut field = String::new();
    for segment in path.as_slice() {
        match segment {
            Segment::Key(name) => {
                if !field.is_empty() {
                    field.push('.');
                }
                field.push_str(name);
            }
            Segment::Index(index) => field.push_str(&format!("[{index}]")),
        }
    }
    OptionLocation::semantic(
        path,
        format!("invalid options for rule `{rule}` at {field}: {detail}"),
    )
}

pub fn nonblank(rule: &str, path: ConfigPath, value: &str) -> Result<()> {
    if value.trim().is_empty() {
        return Err(invalid(rule, path, "must be nonblank"));
    }
    Ok(())
}

pub fn includes(rule: &str, patterns: &[String]) -> Result<()> {
    globs(rule, "include", patterns, repository_pattern)
}

pub fn globs(
    rule: &str,
    key: &str,
    patterns: &[String],
    normalize: impl Fn(&str) -> &str,
) -> Result<()> {
    globs_at(rule, option(key), patterns, normalize)
}

pub fn globs_at(
    rule: &str,
    path: ConfigPath,
    patterns: &[String],
    normalize: impl Fn(&str) -> &str,
) -> Result<()> {
    for (index, pattern) in patterns.iter().enumerate() {
        Glob::new(normalize(pattern))
            .map_err(|error| invalid(rule, path.clone().index(index), error))?;
    }
    Ok(())
}

pub fn repository_glob(pattern: &str) -> Result<Glob, globset::Error> {
    Glob::new(repository_pattern(pattern))
}

pub fn compile_globs<'p>(patterns: impl Iterator<Item = &'p str>) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        builder.add(repository_glob(pattern)?);
    }
    builder.build().map_err(Into::into)
}

fn repository_pattern(pattern: &str) -> &str {
    pattern.trim_start_matches("./")
}
