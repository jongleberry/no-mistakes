/// Whether PostgreSQL could generate an array type with this name for the element.
/// An independently declared type can have the same spelling.
pub fn may_name_generated_array(name: &str, element: &str) -> bool {
    let mut candidate = name;
    for rounds in 1.. {
        let Some(stem) = candidate.strip_prefix('_') else {
            break;
        };
        if matches_stem(stem, name.len(), element, rounds) {
            return true;
        }
        candidate = stem;
    }
    false
}

fn matches_stem(mut stem: &str, name_len: usize, element: &str, rounds: usize) -> bool {
    for remaining in (0..=rounds).rev() {
        let available = 63usize.saturating_sub(name_len - stem.len());
        if stem == clipped(element, available) {
            return true;
        }
        if remaining == 0 {
            break;
        }
        let Some((base, suffix)) = stem.rsplit_once('_') else {
            return false;
        };
        if suffix.starts_with(['0', '+', '-']) || suffix.parse::<i32>().is_err() {
            return false;
        }
        stem = base;
    }
    false
}

fn clipped(name: &str, bytes: usize) -> &str {
    &name[..name.floor_char_boundary(bytes)]
}
