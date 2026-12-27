use super::byte_offset_to_line;

#[test]
fn counts_only_line_feeds_before_the_clamped_byte_offset() {
    for source in ["", "α\r\nβ\r\u{2028}\n\n", &"abcδ\n".repeat(150)] {
        let mut line = 1;
        for (offset, byte) in source.bytes().enumerate() {
            assert_eq!(byte_offset_to_line(source, offset), line, "{offset}");
            line += u32::from(byte == b'\n');
        }
        assert_eq!(byte_offset_to_line(source, source.len()), line);
        assert_eq!(byte_offset_to_line(source, usize::MAX), line);
    }
}
