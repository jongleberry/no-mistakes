//! Compose caller-supplied path suffixes with the glob they reach.
use crate::codebase::ts_source::module_facts::arguments::{ArgumentValue, PathOrigin};

pub(in super::super) enum ScanLiteral<'a> {
    Rooted(&'a PathOrigin, &'a ArgumentValue),
    Cwd(&'a PathOrigin, &'a ArgumentValue),
}

impl<'a> ScanLiteral<'a> {
    pub(super) fn pattern(&self, suffix: &[String]) -> PathOrigin {
        match self {
            Self::Rooted(pattern, _) => rooted(pattern, suffix),
            Self::Cwd(pattern, _) => cwd(pattern, suffix),
        }
    }

    pub(super) fn value(&self) -> &'a ArgumentValue {
        match self {
            Self::Rooted(_, value) | Self::Cwd(_, value) => value,
        }
    }
}

pub(super) fn rooted(pattern: &PathOrigin, suffix: &[String]) -> PathOrigin {
    compose(pattern, suffix, false)
}

pub(super) fn cwd(pattern: &PathOrigin, suffix: &[String]) -> PathOrigin {
    compose(pattern, suffix, true)
}

pub(super) fn scan(pattern: &PathOrigin, prefix: &[String]) -> PathOrigin {
    if prefix.is_empty() {
        return pattern.clone();
    }
    PathOrigin::alternatives(
        pattern
            .atoms()
            .iter()
            .map(|atom| {
                let mut atom = atom.clone();
                let mut segments = Vec::with_capacity(atom.segments.len() + prefix.len());
                segments.extend_from_slice(prefix);
                segments.extend_from_slice(&atom.segments);
                atom.segments = segments;
                atom
            })
            .collect(),
    )
}

fn compose(pattern: &PathOrigin, suffix: &[String], cwd: bool) -> PathOrigin {
    if suffix.is_empty() {
        return pattern.clone();
    }
    PathOrigin::alternatives(
        pattern
            .atoms()
            .iter()
            .map(|atom| compose_atom(atom, suffix, cwd))
            .collect(),
    )
}

fn compose_atom(atom: &PathOrigin, suffix: &[String], cwd: bool) -> PathOrigin {
    let mut atom = atom.clone();
    let mut segments = Vec::with_capacity(atom.segments.len() + suffix.len());
    if cwd {
        segments.extend_from_slice(suffix);
        segments.extend_from_slice(&atom.segments);
        if let Some(length) = atom.glob_cwd_len {
            atom.glob_cwd_len = Some(length + suffix.len());
        }
    } else {
        segments.extend_from_slice(&atom.segments);
        segments.extend_from_slice(suffix);
    }
    atom.segments = segments;
    atom
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "pattern/tests.rs"]
mod tests;
