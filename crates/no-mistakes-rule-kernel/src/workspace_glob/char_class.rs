use anyhow::{bail, Result};

pub(super) enum ClassItem {
    Single(char),
    Range(char, char),
}

pub(super) struct CharClass {
    pub(super) negated: bool,
    pub(super) items: Vec<ClassItem>,
}

impl CharClass {
    pub(super) fn matches(&self, ch: char) -> bool {
        let hit = self.items.iter().any(|item| match *item {
            ClassItem::Single(c) => c == ch,
            ClassItem::Range(lo, hi) => ch >= lo && ch <= hi,
        });
        hit != self.negated
    }
}

pub(super) fn skip_class(chars: &[char], start: usize) -> Result<usize> {
    let (_, next) = parse_class(chars, start)?;
    Ok(next)
}

pub(super) fn parse_class(chars: &[char], start: usize) -> Result<(CharClass, usize)> {
    let mut i = start + 1;
    let negated = i < chars.len() && matches!(chars[i], '!' | '^');
    if negated {
        i += 1;
    }
    let mut items = Vec::new();
    let mut first = true;
    while i < chars.len() {
        if chars[i] == ']' && !first {
            return Ok((CharClass { negated, items }, i + 1));
        }
        first = false;
        let lo = read_class_char(chars, &mut i)?;
        if i + 1 < chars.len() && chars[i] == '-' && chars[i + 1] != ']' {
            i += 1;
            let hi = read_class_char(chars, &mut i)?;
            items.push(ClassItem::Range(lo, hi));
        } else {
            items.push(ClassItem::Single(lo));
        }
    }
    bail!("unclosed '[' in workspace glob")
}

fn read_class_char(chars: &[char], i: &mut usize) -> Result<char> {
    if chars[*i] == '\\' {
        *i += 1;
        if *i >= chars.len() {
            bail!("unclosed '[' in workspace glob");
        }
    }
    let ch = chars[*i];
    *i += 1;
    Ok(ch)
}
