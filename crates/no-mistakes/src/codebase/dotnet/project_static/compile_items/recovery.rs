// After an XML error, only replay complete direct children of the project.
// The streaming reader finds element boundaries even inside comments or CDATA.
pub(super) fn prefix(xml: &str) -> String {
    use quick_xml::{events::Event, Reader};
    let mut reader = Reader::from_str(xml);
    let mut depth = 0usize;
    let mut end = 0;
    loop {
        match reader.read_event() {
            Ok(Event::Start(_)) => depth += 1,
            Ok(Event::End(_)) => depth = depth.saturating_sub(1),
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        if depth == 1 {
            end = reader.buffer_position() as usize;
        }
    }
    format!("{}</Project>", &xml[..end])
}
