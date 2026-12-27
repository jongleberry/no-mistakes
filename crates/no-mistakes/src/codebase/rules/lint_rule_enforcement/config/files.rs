use super::{Layer, Object};
use anyhow::{ensure, Context, Result};

pub(super) enum Scope {
    All,
    Patterns {
        include: Vec<FilePattern>,
        exclude: Vec<FilePattern>,
    },
    // A glob outside the supported subset only affects rules in this layer.
    Unknown(String),
}

pub(super) struct FilePattern {
    matcher: globset::GlobMatcher,
    selects_extensions: bool,
}

impl Layer {
    pub(super) fn matches(&self, file: &str, select_extension: bool) -> bool {
        let Scope::Patterns { include, exclude } = &self.files else {
            return matches!(self.files, Scope::All) && !select_extension;
        };
        file.strip_prefix(&self.directory).is_some_and(|relative| {
            include.iter().any(|pattern| {
                (!select_extension || pattern.selects_extensions)
                    && pattern.matcher.is_match(relative)
            }) && !exclude
                .iter()
                .any(|pattern| pattern.matcher.is_match(relative))
        })
    }
}

impl Scope {
    pub(super) fn parse(object: &Object, flat: bool) -> Result<Self> {
        let Some(files) = object.get("files") else {
            return Ok(Self::All);
        };
        let files = files.as_array().context("expected files array")?;
        ensure!(!files.is_empty(), "empty files array");
        let exclude = object.get("excludeFiles").map_or(Ok(&[][..]), |value| {
            value
                .as_array()
                .map(Vec::as_slice)
                .context("expected excludeFiles array")
        })?;
        let mut unsupported = None;
        let mut include = Vec::new();
        let mut excluded = Vec::new();
        for (values, patterns) in [(files.as_slice(), &mut include), (exclude, &mut excluded)] {
            for value in values {
                let pattern = value.as_str().context("expected literal file pattern")?;
                let Some(compiled) = compile_pattern(pattern, flat)? else {
                    unsupported.get_or_insert(pattern);
                    continue;
                };
                patterns.push(compiled);
            }
        }
        if let Some(pattern) = unsupported {
            return Ok(Self::Unknown(pattern.to_owned()));
        }
        Ok(Self::Patterns {
            include,
            exclude: excluded,
        })
    }
}

fn compile_pattern(pattern: &str, flat: bool) -> Result<Option<FilePattern>> {
    if pattern.is_empty()
        || pattern.starts_with('/')
        || pattern.contains("..")
        || pattern.contains("//")
        || !pattern
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || b"_./-*".contains(&ch))
    {
        ensure!(!flat, "unsupported lint file glob");
        return Ok(None);
    }
    ensure!(!flat || pattern.contains('/'), "unsupported lint file glob");
    ensure!(
        !flat || !pattern.starts_with("./"),
        "unsupported ESLint file prefix"
    );
    // Oxlint matches a bare filename against any basename. An explicit ./ anchors it.
    let anchored;
    let pattern = if pattern.contains('/') {
        pattern.strip_prefix("./").unwrap_or(pattern)
    } else {
        anchored = format!("**/{pattern}");
        &anchored
    };
    Ok(Some(FilePattern {
        matcher: globset::GlobBuilder::new(pattern)
            .literal_separator(true)
            .build()?
            .compile_matcher(),
        selects_extensions: !pattern.ends_with("/*") && !pattern.ends_with("/**"),
    }))
}
