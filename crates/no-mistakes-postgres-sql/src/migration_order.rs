use std::cmp::Ordering;

#[cfg(test)]
mod tests;

/// Compares two files: by directory, then by number when both names have one,
/// else by name. Over more than two files that can form a circle
/// (`s3` < `h264` < `orders` < `s3`), so never pass this to a sort. Use
/// [`sort_sql_files`].
#[doc(hidden)]
pub fn cmp_sql_rel(left: &str, right: &str) -> Ordering {
    cmp_keys(&sort_key(left), &sort_key(right))
}

/// Sorts files into replay order: by name, then each file in turn moves back
/// while [`cmp_sql_rel`] puts it before its neighbour. Rust's sort does the same
/// with up to 20 files. Longer lists can panic there when the comparison has a circle.
/// Without a circle this is the order of [`cmp_sql_rel`].
#[doc(hidden)]
pub fn sort_sql_files<T>(files: &mut [T], rel: impl Fn(&T) -> String) {
    files.sort_by_cached_key(|file| {
        let rel = rel(file);
        let (dir, name) = split_rel(&rel);
        (dir.to_owned(), name.to_owned())
    });
    let rels: Vec<String> = files.iter().map(rel).collect();
    let mut keys: Vec<SortKey<'_>> = rels.iter().map(|rel| sort_key(rel)).collect();
    for index in 1..keys.len() {
        let later = keys[..index]
            .iter()
            .rev()
            .take_while(|before| cmp_keys(&keys[index], before).is_lt())
            .count();
        keys[index - later..=index].rotate_right(1);
        files[index - later..=index].rotate_right(1);
    }
}

/// Directory, first number in the name, and name.
type SortKey<'a> = (&'a str, Option<u64>, &'a str);

fn sort_key(rel: &str) -> SortKey<'_> {
    let (dir, name) = split_rel(rel);
    (dir, version_prefix(name), name)
}

fn cmp_keys(left: &SortKey<'_>, right: &SortKey<'_>) -> Ordering {
    let by_number = match (left.1, right.1) {
        (Some(left), Some(right)) => left.cmp(&right),
        _ => Ordering::Equal,
    };
    left.0
        .cmp(right.0)
        .then(by_number)
        .then_with(|| left.2.cmp(right.2))
}

fn split_rel(rel: &str) -> (&str, &str) {
    rel.rsplit_once('/').unwrap_or(("", rel))
}

fn version_prefix(name: &str) -> Option<u64> {
    let start = name.find(|character: char| character.is_ascii_digit())?;
    let digits = name[start..].bytes().take_while(u8::is_ascii_digit).count();
    name[start..start + digits].parse().ok()
}
