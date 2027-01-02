use super::{tokenize_inline, InlinePart};

#[derive(Clone, Copy, PartialEq, Eq)]
enum RefAtom {
    Byte(u8),
    Percent(u8, u8),
    Hole,
}

#[derive(Clone, Copy)]
enum PatAtom {
    Byte(u8),
    Percent(u8, u8),
    AnyOne,
    Star,
}

pub(super) fn inline_match(reference: &str, pattern: &str, hole_matches_lit: bool) -> bool {
    let ref_atoms = tokenize_ref(reference);
    let pat_atoms = tokenize_pat_atoms(pattern);
    let mut dead = vec![false; (ref_atoms.len() + 1) * (pat_atoms.len() + 1)];
    atom_dp(&ref_atoms, &pat_atoms, 0, 0, hole_matches_lit, &mut dead)
}

fn tokenize_ref(reference: &str) -> Vec<RefAtom> {
    let bytes = reference.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' && bytes.get(i + 1) == Some(&b'{') {
            i += 2;
            let mut depth = 1usize;
            while i < bytes.len() && depth > 0 {
                if bytes[i] == b'{' {
                    depth += 1;
                } else if bytes[i] == b'}' {
                    depth -= 1;
                }
                i += 1;
            }
            out.push(RefAtom::Hole);
        } else if bytes[i] == b'%' && i + 2 < bytes.len() {
            out.push(RefAtom::Percent(
                bytes[i + 1].to_ascii_lowercase(),
                bytes[i + 2].to_ascii_lowercase(),
            ));
            i += 3;
        } else {
            out.push(RefAtom::Byte(bytes[i]));
            i += 1;
        }
    }
    out
}

fn tokenize_pat_atoms(pattern: &str) -> Vec<PatAtom> {
    let mut out = Vec::new();
    for part in tokenize_inline(pattern) {
        match part {
            InlinePart::Lit(lit) => {
                let bytes = lit.as_bytes();
                let mut i = 0;
                while i < bytes.len() {
                    if bytes[i] == b'%' && i + 2 < bytes.len() {
                        out.push(PatAtom::Percent(
                            bytes[i + 1].to_ascii_lowercase(),
                            bytes[i + 2].to_ascii_lowercase(),
                        ));
                        i += 3;
                    } else {
                        out.push(PatAtom::Byte(bytes[i]));
                        i += 1;
                    }
                }
            }
            InlinePart::Param { optional, rest } => {
                if !optional && !rest {
                    out.push(PatAtom::AnyOne);
                }
                out.push(PatAtom::Star);
            }
        }
    }
    out
}

fn atom_dp(
    ref_atoms: &[RefAtom],
    pat_atoms: &[PatAtom],
    ri: usize,
    pi: usize,
    hole_matches_lit: bool,
    dead: &mut [bool],
) -> bool {
    if ri == ref_atoms.len() && pi == pat_atoms.len() {
        return true;
    }
    let key = ri * (pat_atoms.len() + 1) + pi;
    if dead[key] {
        return false;
    }
    let mut matched = false;
    if let Some(&pat) = pat_atoms.get(pi) {
        match pat {
            PatAtom::Star => {
                matched = atom_dp(ref_atoms, pat_atoms, ri, pi + 1, hole_matches_lit, dead)
                    || (ri < ref_atoms.len()
                        && atom_dp(ref_atoms, pat_atoms, ri + 1, pi, hole_matches_lit, dead));
            }
            PatAtom::AnyOne if ri < ref_atoms.len() => {
                matched = atom_dp(ref_atoms, pat_atoms, ri + 1, pi + 1, hole_matches_lit, dead);
            }
            PatAtom::Byte(b) if ref_atoms.get(ri) == Some(&RefAtom::Byte(b)) => {
                matched = atom_dp(ref_atoms, pat_atoms, ri + 1, pi + 1, hole_matches_lit, dead);
            }
            PatAtom::Percent(h1, h2) if ref_atoms.get(ri) == Some(&RefAtom::Percent(h1, h2)) => {
                matched = atom_dp(ref_atoms, pat_atoms, ri + 1, pi + 1, hole_matches_lit, dead);
            }
            _ => {}
        }
    }
    if !matched && hole_matches_lit && ref_atoms.get(ri) == Some(&RefAtom::Hole) {
        matched = atom_dp(ref_atoms, pat_atoms, ri + 1, pi, hole_matches_lit, dead)
            || (pi < pat_atoms.len()
                && atom_dp(ref_atoms, pat_atoms, ri, pi + 1, hole_matches_lit, dead));
    }
    if !matched {
        dead[key] = true;
    }
    matched
}
