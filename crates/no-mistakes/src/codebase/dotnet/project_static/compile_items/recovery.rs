// After an XML error, replay complete elements and close their unclosed
// ancestors. The streaming reader finds element boundaries even inside
// comments or CDATA.
pub(super) fn prefix(xml: &str, pos: roxmltree::TextPos) -> String {
    use quick_xml::{events::Event, Reader};
    let mut reader = Reader::from_str(xml);
    // The streaming reader accepts balanced tags with invalid attributes.
    // Never commit an element across the strict parser's first diagnostic.
    let limit = error_offset(xml, pos);
    let mut depth = 0usize;
    let mut end = 0;
    let mut open = Vec::new();
    let mut open_at_end = Vec::new();
    loop {
        let event = reader.read_event();
        let position = reader.buffer_position() as usize;
        if position > limit {
            break;
        }
        match event {
            Ok(Event::Start(element)) => {
                depth += 1;
                open.push(element.name().as_ref().to_owned());
                if depth == 1 {
                    end = position;
                    open_at_end = open.clone();
                }
            }
            Ok(Event::Empty(_)) => {
                if depth >= 1 {
                    end = position;
                    open_at_end = open.clone();
                }
            }
            Ok(Event::End(_)) => {
                let closing_root = depth == 1;
                depth = depth.saturating_sub(1);
                open.pop();
                if closing_root {
                    return xml[..position].to_string();
                }
                if depth >= 1 {
                    end = position;
                    open_at_end = open.clone();
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    if end == 0 {
        return String::new();
    }
    let mut recovered = xml[..end].to_string();
    for tag in open_at_end.iter().rev() {
        recovered.push_str("</");
        recovered.push_str(tag);
        recovered.push('>');
    }
    recovered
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

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests {
    use super::prefix;

    fn recover(xml: &str) -> String {
        let error = roxmltree::Document::parse(xml).unwrap_err();
        prefix(xml, error.pos())
    }

    #[test]
    fn preserves_complete_items_inside_an_unclosed_item_group() {
        let xml = concat!(
            "<Project>\n",
            "  <ItemGroup>\n",
            "    <Compile Include=\"../linked/Tests.cs\" />\n",
            "    <Broken Attribute=\"one\" Attribute=\"two\" />\n",
            "  </ItemGroup>\n",
            "</Project>\n",
        );
        let recovered = recover(xml);
        assert!(recovered.contains("<Compile Include=\"../linked/Tests.cs\" />"));
        assert!(!recovered.contains("<Broken"));
        roxmltree::Document::parse(&recovered).unwrap();
    }

    #[test]
    fn preserves_project_root_when_the_first_child_is_malformed() {
        let xml = concat!(
            "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
            "  <PropertyGroup Condition=\"one\" Condition=\"two\">\n",
            "    <IsTestProject>true</IsTestProject>\n",
            "  </PropertyGroup>\n",
            "</Project>\n",
        );
        let recovered = recover(xml);
        assert!(recovered.contains("<Project Sdk=\"Microsoft.NET.Sdk\">"));
        assert!(!recovered.contains("<PropertyGroup"));
        roxmltree::Document::parse(&recovered).unwrap();
    }

    #[test]
    fn preserves_complete_direct_children_without_duplicating_project_close() {
        let xml = concat!(
            "<Project>\n",
            "  <ItemGroup><Compile Include=\"Local.cs\" /></ItemGroup>\n",
            "  <Broken Attribute=\"one\" Attribute=\"two\" />\n",
            "</Project>\n",
        );
        let recovered = recover(xml);
        assert_eq!(recovered.matches("</Project>").count(), 1);
        roxmltree::Document::parse(&recovered).unwrap();
    }
}
