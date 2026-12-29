use super::char_class::{parse_class, skip_class, CharClass};
use anyhow::{bail, Result};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ExtKind {
    Not,
    NotPrefix,
    ZeroOrMore,
    OneOrMore,
    ZeroOrOne,
    One,
}

pub(super) enum Atom {
    Literal(char),
    AnyChar,
    Star,
    Class(CharClass),
    Brace(Vec<Vec<Atom>>),
    Ext { kind: ExtKind, alts: Vec<Vec<Atom>> },
}

pub(super) enum Segment {
    DoubleStar,
    Atoms(Vec<Atom>),
}

pub(super) fn parse_segments(pattern: &str, vitest: bool) -> Result<Vec<Segment>> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut segments = Vec::new();
    let mut start = 0;
    let mut paren_depth = 0usize;
    let mut brace_depth = 0usize;
    let mut i = 0;

    while i < chars.len() {
        match chars[i] {
            '\\' => {
                i += 2;
                continue;
            }
            '[' => {
                i = skip_class(&chars, i)?;
                continue;
            }
            '(' => paren_depth += 1,
            '/' if vitest && paren_depth > 0 => bail!("cross-directory Vitest group"),
            ')' => {
                if paren_depth == 0 {
                    bail!("unmatched ')' in workspace glob");
                }
                paren_depth -= 1;
            }
            '{' => brace_depth += 1,
            '}' => {
                if brace_depth == 0 {
                    bail!("unmatched '}}' in workspace glob");
                }
                brace_depth -= 1;
            }
            '/' if paren_depth == 0 && brace_depth == 0 => {
                segments.push(parse_one_segment(&chars[start..i], vitest)?);
                start = i + 1;
            }
            _ => {}
        }
        if vitest && paren_depth + brace_depth > 32 {
            bail!("Vitest pattern nested too deeply");
        }
        i += 1;
    }
    if paren_depth != 0 || brace_depth != 0 {
        bail!("unclosed group in workspace glob");
    }
    segments.push(parse_one_segment(&chars[start..], vitest)?);
    Ok(segments)
}

fn parse_one_segment(chars: &[char], vitest: bool) -> Result<Segment> {
    if chars == ['*', '*'] {
        return Ok(Segment::DoubleStar);
    }
    let (atoms, pos) = parse_atoms(chars, 0, None, vitest)?;
    if pos != chars.len() {
        bail!("unexpected delimiter in workspace glob");
    }
    Ok(Segment::Atoms(atoms))
}

fn parse_atoms(
    chars: &[char],
    mut i: usize,
    stop: Option<(char, char)>,
    vitest: bool,
) -> Result<(Vec<Atom>, usize)> {
    let mut atoms = Vec::new();
    while i < chars.len() {
        if let Some((sep, close)) = stop {
            if chars[i] == sep || chars[i] == close {
                break;
            }
        }
        let group = ext_prefix(chars, i)
            .map(|kind| (kind, i + 2))
            .or_else(|| (vitest && chars[i] == '(').then_some((ExtKind::One, i + 1)));
        if let Some((mut kind, start)) = group {
            let (alts, next) = parse_group(chars, start, '|', ')', vitest)?;
            if vitest && kind == ExtKind::Not && next < chars.len() {
                kind = ExtKind::NotPrefix;
            }
            atoms.push(Atom::Ext { kind, alts });
            i = next;
            continue;
        }
        match chars[i] {
            '\\' => {
                let ch = *chars.get(i + 1).unwrap_or(&'\\');
                atoms.push(Atom::Literal(ch));
                i = (i + 2).min(chars.len());
            }
            '?' => {
                atoms.push(Atom::AnyChar);
                i += 1;
            }
            '*' => {
                atoms.push(Atom::Star);
                i += 1;
            }
            '[' => {
                let (class, next) = parse_class(chars, i)?;
                atoms.push(Atom::Class(class));
                i = next;
            }
            '{' => {
                let (alts, next) = parse_group(chars, i + 1, ',', '}', vitest)?;
                // Ranges have already expanded. Without a comma Vitest keeps
                // both delimiters, including around nested pattern tokens.
                if vitest && alts.len() == 1 {
                    atoms.push(Atom::Literal('{'));
                    atoms.extend(alts.into_iter().flatten());
                    atoms.push(Atom::Literal('}'));
                } else {
                    atoms.push(Atom::Brace(alts));
                }
                i = next;
            }
            ch => {
                atoms.push(Atom::Literal(ch));
                i += 1;
            }
        }
    }
    Ok((atoms, i))
}

fn parse_group(
    chars: &[char],
    mut i: usize,
    sep: char,
    close: char,
    vitest: bool,
) -> Result<(Vec<Vec<Atom>>, usize)> {
    let mut alts = Vec::new();
    loop {
        let (alt, next) = parse_atoms(chars, i, Some((sep, close)), vitest)?;
        alts.push(alt);
        if next >= chars.len() {
            bail!("unclosed '{close}' in workspace glob");
        }
        if chars[next] == close {
            return Ok((alts, next + 1));
        }
        i = next + 1;
    }
}

fn ext_prefix(chars: &[char], i: usize) -> Option<ExtKind> {
    if chars.get(i + 1) != Some(&'(') {
        return None;
    }
    match chars[i] {
        '!' => Some(ExtKind::Not),
        '*' => Some(ExtKind::ZeroOrMore),
        '+' => Some(ExtKind::OneOrMore),
        '?' => Some(ExtKind::ZeroOrOne),
        '@' => Some(ExtKind::One),
        _ => None,
    }
}
