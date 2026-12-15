pub(super) use no_mistakes_rule_kernel::disable_comments::{
    comment_rule_part, inline_rule_part, leading_next_line_rule_part,
    matching_disable_directive_tracking,
};
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub(super) use no_mistakes_rule_kernel::disable_comments::has_disable_line_comment_tracking;

pub(super) fn line_markers(source: &str) -> (bool, bool) {
    const PREFIX: &[u8] = b"no-mistakes-disable-";
    let bytes = source.as_bytes();
    let mut inline = false;
    let mut next = false;
    for start in memchr::memmem::find_iter(bytes, PREFIX) {
        let suffix = &bytes[start + PREFIX.len()..];
        inline |= suffix.starts_with(b"line ");
        next |= suffix.starts_with(b"next-line ");
        if inline && next {
            break;
        }
    }
    (inline, next)
}
