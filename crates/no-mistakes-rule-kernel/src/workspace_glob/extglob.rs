use super::extglob_parse::{parse_segments, Atom, ExtKind, Segment};
use anyhow::Result;

pub fn has_extglob(pattern: &str) -> bool {
    let bytes = pattern.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'[' => {
                i += 1;
                if i < bytes.len() && matches!(bytes[i], b'!' | b'^') {
                    i += 1;
                }
                if i < bytes.len() && bytes[i] == b']' {
                    i += 1;
                }
                while i < bytes.len() && bytes[i] != b']' {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
                i += 1;
            }
            b'!' | b'*' | b'+' | b'?' | b'@' if bytes.get(i + 1) == Some(&b'(') => return true,
            _ => i += 1,
        }
    }
    false
}

pub struct ExtGlobPattern {
    segments: Vec<Segment>,
}

impl ExtGlobPattern {
    pub fn compile(pattern: &str) -> Result<Self> {
        Ok(Self {
            segments: parse_segments(pattern, false)?,
        })
    }

    pub(super) fn vitest(pattern: &str) -> Result<Self> {
        Ok(Self {
            segments: parse_segments(pattern, true)?,
        })
    }

    pub fn is_match(&self, path: &str) -> bool {
        let path_segments: Vec<&str> = if path.is_empty() {
            Vec::new()
        } else {
            path.split('/').collect()
        };
        let rows = self.segments.len() + 1;
        let cols = path_segments.len() + 1;
        let mut memo = vec![None; rows * cols];
        match_segments(&self.segments, &path_segments, 0, 0, cols, &mut memo)
    }
}

fn match_segments(
    pat: &[Segment],
    path: &[&str],
    pi: usize,
    si: usize,
    cols: usize,
    memo: &mut [Option<bool>],
) -> bool {
    let key = pi * cols + si;
    if let Some(cached) = memo[key] {
        return cached;
    }
    let matched = match pat.get(pi) {
        None => si == path.len(),
        Some(Segment::DoubleStar) => {
            match_segments(pat, path, pi + 1, si, cols, memo)
                || (si < path.len() && match_segments(pat, path, pi, si + 1, cols, memo))
        }
        Some(Segment::Atoms(atoms)) => {
            // A brace alternative can consume multiple components. Bound the
            // candidate by the literal separators instead of expanding products.
            let mut chars = Vec::new();
            (si..path.len().min(si + 1 + separators(atoms))).any(|end| {
                if end > si {
                    chars.push('/');
                }
                chars.extend(path[end].chars());
                match_atoms(atoms, &chars) && match_segments(pat, path, pi + 1, end + 1, cols, memo)
            })
        }
    };
    memo[key] = Some(matched);
    matched
}

fn separators(atoms: &[Atom]) -> usize {
    atoms
        .iter()
        .map(|atom| match atom {
            Atom::Literal('/') => 1,
            Atom::Brace(alts) => alts.iter().map(|alt| separators(alt)).max().unwrap_or(0),
            _ => 0,
        })
        .sum()
}

struct AtomMatcher<'a> {
    atoms: &'a [Atom],
    chars: &'a [char],
    cols: usize,
    memo: Vec<Option<bool>>,
}

fn match_atoms(atoms: &[Atom], chars: &[char]) -> bool {
    let cols = chars.len() + 1;
    let mut matcher = AtomMatcher {
        atoms,
        chars,
        cols,
        memo: vec![None; (atoms.len() + 1) * cols],
    };
    matcher.matches_at(0, 0)
}

impl AtomMatcher<'_> {
    fn matches_at(&mut self, ai: usize, ci: usize) -> bool {
        let key = ai * self.cols + ci;
        if let Some(cached) = self.memo[key] {
            return cached;
        }
        let matched = match self.atoms.get(ai) {
            None => ci == self.chars.len(),
            Some(Atom::Literal(ch)) => {
                ci < self.chars.len() && self.chars[ci] == *ch && self.matches_at(ai + 1, ci + 1)
            }
            Some(Atom::AnyChar) => {
                self.chars.get(ci).is_some_and(|c| *c != '/') && self.matches_at(ai + 1, ci + 1)
            }
            Some(Atom::Star) => {
                self.matches_at(ai + 1, ci)
                    || (self.chars.get(ci).is_some_and(|c| *c != '/')
                        && self.matches_at(ai, ci + 1))
            }
            Some(Atom::Class(class)) => {
                ci < self.chars.len()
                    && self.chars[ci] != '/'
                    && class.matches(self.chars[ci])
                    && self.matches_at(ai + 1, ci + 1)
            }
            Some(Atom::Brace(alts)) => self.match_any_alt(ai, ci, alts),
            Some(Atom::Ext { kind, alts }) => self.match_ext(ai, ci, *kind, alts),
        };
        self.memo[key] = Some(matched);
        matched
    }

    fn match_any_alt(&mut self, ai: usize, ci: usize, alts: &[Vec<Atom>]) -> bool {
        (ci..=self.chars.len()).any(|end| {
            alts.iter()
                .any(|alt| match_atoms(alt, &self.chars[ci..end]))
                && self.matches_at(ai + 1, end)
        })
    }

    fn match_ext(&mut self, ai: usize, ci: usize, kind: ExtKind, alts: &[Vec<Atom>]) -> bool {
        match kind {
            ExtKind::One => self.match_any_alt(ai, ci, alts),
            ExtKind::ZeroOrOne => self.matches_at(ai + 1, ci) || self.match_any_alt(ai, ci, alts),
            // With a suffix, picomatch tests a negative lookahead at the
            // start of the group, before consuming the wildcard.
            ExtKind::NotPrefix => {
                !(ci..=self.chars.len()).any(|end| {
                    alts.iter()
                        .any(|alt| match_atoms(alt, &self.chars[ci..end]))
                }) && (ci..=self.chars.len()).any(|end| self.matches_at(ai + 1, end))
            }
            ExtKind::Not => (ci..=self.chars.len()).any(|end| {
                !self.chars[ci..end].contains(&'/')
                    && !alts
                        .iter()
                        .any(|alt| match_atoms(alt, &self.chars[ci..end]))
                    && self.matches_at(ai + 1, end)
            }),
            ExtKind::ZeroOrMore => {
                self.matches_at(ai + 1, ci)
                    || ((ci + 1)..=self.chars.len()).any(|end| {
                        alts.iter()
                            .any(|alt| match_atoms(alt, &self.chars[ci..end]))
                            && self.matches_at(ai, end)
                    })
            }
            ExtKind::OneOrMore => (ci..=self.chars.len()).any(|end| {
                alts.iter()
                    .any(|alt| match_atoms(alt, &self.chars[ci..end]))
                    && (self.matches_at(ai + 1, end) || (end > ci && self.matches_at(ai, end)))
            }),
        }
    }
}
