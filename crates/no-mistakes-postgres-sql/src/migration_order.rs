use std::cmp::Ordering;
use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

/// Compares two files: by number when both names have one, else by name. Over
/// more than two files that can form a circle (`s3` < `h264` < `orders` < `s3`),
/// so never pass this to a sort. Use [`sort_sql_files`].
#[doc(hidden)]
pub fn cmp_sql_rel(left: &str, right: &str) -> Ordering {
    let (left_dir, left_name) = split_rel(left);
    let (right_dir, right_name) = split_rel(right);
    left_dir
        .cmp(right_dir)
        .then_with(|| cmp_versioned_name(left_name, right_name))
}

/// Sorts files into replay order. Numbered files keep their number order and
/// unnumbered files their name order. An unnumbered file goes where the fewest
/// numbered files are on the wrong side of its name. This is the order of
/// [`cmp_sql_rel`] wherever that has no circle, however the files are listed.
#[doc(hidden)]
pub fn sort_sql_files<T>(files: &mut [T], rel: impl Fn(&T) -> String) {
    let mut numbered: BTreeMap<String, Vec<(u64, String)>> = BTreeMap::new();
    for file in files.iter() {
        let rel = rel(file);
        let (dir, name) = split_rel(&rel);
        if let Some(version) = version_prefix(name) {
            let names = numbered.entry(dir.to_owned()).or_default();
            names.push((version, name.to_owned()));
        }
    }
    for names in numbered.values_mut() {
        names.sort();
    }
    files.sort_by_cached_key(|file| {
        let rel = rel(file);
        let (dir, name) = split_rel(&rel);
        let names = numbered.get(dir).map_or(&[][..], Vec::as_slice);
        let version = version_prefix(name);
        let slot = match version {
            Some(version) => {
                1 + names.partition_point(|(other, other_name)| {
                    (*other, other_name.as_str()) < (version, name)
                })
            }
            None => numbered_before(names, name),
        };
        (dir.to_owned(), slot, version.is_none(), name.to_owned())
    });
}

/// How many of a directory's numbered files run before an unnumbered one. On a
/// tie the unnumbered file runs later, as it may need what the others create.
fn numbered_before(names: &[(u64, String)], name: &str) -> usize {
    let (mut score, mut best, mut slot) = (0_i64, 0_i64, 0);
    for (index, (_, other)) in names.iter().enumerate() {
        score += if other.as_str() < name { 1 } else { -1 };
        if score >= best {
            (best, slot) = (score, index + 1);
        }
    }
    slot
}

fn split_rel(rel: &str) -> (&str, &str) {
    rel.rsplit_once('/').unwrap_or(("", rel))
}

fn cmp_versioned_name(left: &str, right: &str) -> Ordering {
    match (version_prefix(left), version_prefix(right)) {
        (Some(left_version), Some(right_version)) => left_version
            .cmp(&right_version)
            .then_with(|| left.cmp(right)),
        _ => left.cmp(right),
    }
}

fn version_prefix(name: &str) -> Option<u64> {
    let start = name.find(|character: char| character.is_ascii_digit())?;
    let digits = name[start..].bytes().take_while(u8::is_ascii_digit).count();
    name[start..start + digits].parse().ok()
}
