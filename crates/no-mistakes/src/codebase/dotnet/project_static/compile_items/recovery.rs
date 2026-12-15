// After an XML error, only replay complete direct children of the project.
// The streaming reader finds element boundaries even inside comments or CDATA.
pub(super) fn prefix(xml: &str, pos: roxmltree::TextPos) -> String {
    use quick_xml::{events::Event, Reader};
    let mut reader = Reader::from_str(xml);
    // The streaming reader accepts balanced tags with invalid attributes.
    // Never commit a child across the strict parser's first diagnostic.
    let limit = error_offset(xml, pos);
    let mut depth = 0usize;
    let mut end = 0;
    loop {
        match reader.read_event() {
            Ok(Event::Start(_)) => depth += 1,
            Ok(Event::End(_)) => depth = depth.saturating_sub(1),
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        if reader.buffer_position() as usize > limit {
            break;
        }
        if depth == 1 {
            end = reader.buffer_position() as usize;
        }
    }
    format!("{}</Project>", &xml[..end])
}

// Convert the parser's one-based character coordinates to a byte boundary.
// Truncation errors have no location and report 1:1.
fn error_offset(xml: &str, pos: roxmltree::TextPos) -> usize {
    if (pos.row, pos.col) == (1, 1) {
        return xml.len();
    }
    let (mut row, mut col) = (1, 1);
    for (byte, ch) in xml.char_indices() {
        if (row, col) == (pos.row, pos.col) {
            return byte;
        }
        if ch == '\n' {
            row += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    xml.len()
}
