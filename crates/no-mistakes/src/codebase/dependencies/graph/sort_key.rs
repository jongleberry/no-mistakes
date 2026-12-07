/// Concatenated `node_sort_key` bytes.
///
/// Paths may contain `#`, so parts must not be compared sequentially.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct NodeSortKey {
    bytes: Box<[u8]>,
}

impl NodeSortKey {
    fn new(
        path: Option<Arc<Path>>,
        mid: &'static str,
        name: Option<Arc<str>>,
        step: Option<usize>,
    ) -> Self {
        // Match `node_sort_key` / `cmp_node_sort_keys` via `RepoPath::slash_portable_cow`:
        // clean UTF-8 paths borrow without allocating, while backslashes and invalid
        // sequences allocate once to normalize `\` to `/` and preserve U+FFFD order.
        let path_display;
        let path_bytes: &[u8] = match path.as_ref() {
            None => b"",
            Some(path) => {
                path_display = no_mistakes_invocation::RepoPath::slash_portable_cow(path);
                path_display.as_bytes()
            }
        };
        let mid_bytes = mid.as_bytes();
        let name_bytes = name.as_deref().map(str::as_bytes).unwrap_or(b"");
        let mut suffix = [0u8; 32];
        let step_bytes = match step {
            Some(step) => write_step_suffix(step, &mut suffix).as_bytes(),
            None => b"",
        };
        let mut bytes = Vec::with_capacity(
            path_bytes.len() + mid_bytes.len() + name_bytes.len() + step_bytes.len(),
        );
        bytes.extend_from_slice(path_bytes);
        bytes.extend_from_slice(mid_bytes);
        bytes.extend_from_slice(name_bytes);
        bytes.extend_from_slice(step_bytes);
        Self {
            bytes: bytes.into_boxed_slice(),
        }
    }
}

fn write_step_suffix(step: usize, buf: &mut [u8; 32]) -> &str {
    const PREFIX: &[u8] = b"/step:";
    buf[..PREFIX.len()].copy_from_slice(PREFIX);
    let digit_len = write_decimal(step, &mut buf[PREFIX.len()..]);
    std::str::from_utf8(&buf[..PREFIX.len() + digit_len]).expect("step suffix is ASCII")
}

fn write_decimal(mut value: usize, buf: &mut [u8]) -> usize {
    let mut digits = [0u8; 20];
    let mut start = digits.len();
    loop {
        start -= 1;
        digits[start] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    let written = &digits[start..];
    buf[..written.len()].copy_from_slice(written);
    written.len()
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "Tested helper for cmp_node_sort_keys.")
)]
fn cmp_concatenated(
    left: &[std::borrow::Cow<'_, str>; 4],
    right: &[std::borrow::Cow<'_, str>; 4],
) -> std::cmp::Ordering {
    cmp_concatenated_bytes(
        &[
            left[0].as_bytes(),
            left[1].as_bytes(),
            left[2].as_bytes(),
            left[3].as_bytes(),
        ],
        &[
            right[0].as_bytes(),
            right[1].as_bytes(),
            right[2].as_bytes(),
            right[3].as_bytes(),
        ],
    )
}

/// Byte-identical to concatenating the slices, then `memcmp`.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "Tested helper for cmp_node_sort_keys.")
)]
fn cmp_concatenated_bytes(left: &[&[u8]], right: &[&[u8]]) -> std::cmp::Ordering {
    let mut left_i = 0;
    let mut right_i = 0;
    let mut left_off = 0;
    let mut right_off = 0;
    loop {
        while left_i < left.len() && left_off >= left[left_i].len() {
            left_i += 1;
            left_off = 0;
        }
        while right_i < right.len() && right_off >= right[right_i].len() {
            right_i += 1;
            right_off = 0;
        }
        match (left_i < left.len(), right_i < right.len()) {
            (false, false) => return std::cmp::Ordering::Equal,
            (false, true) => return std::cmp::Ordering::Less,
            (true, false) => return std::cmp::Ordering::Greater,
            (true, true) => {
                let left_rest = &left[left_i][left_off..];
                let right_rest = &right[right_i][right_off..];
                let n = left_rest.len().min(right_rest.len());
                let order = left_rest[..n].cmp(&right_rest[..n]);
                if order != std::cmp::Ordering::Equal {
                    return order;
                }
                left_off += n;
                right_off += n;
            }
        }
    }
}
