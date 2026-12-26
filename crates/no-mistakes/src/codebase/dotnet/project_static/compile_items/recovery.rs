const MSBUILD_NAMESPACE: &str = "http://schemas.microsoft.com/developer/msbuild/2003";

pub(super) fn parse_project_xml<'a>(
    xml: &'a str,
    recovered: &'a mut String,
) -> (Option<roxmltree::Document<'a>>, Option<String>) {
    match roxmltree::Document::parse(xml) {
        Ok(project) => match validate_root(project.root_element()) {
            Ok(()) => (Some(project), None),
            Err(error) => (None, Some(error)),
        },
        Err(error) => {
            let message = error.to_string();
            *recovered = prefix(xml, error.pos());
            let project = roxmltree::Document::parse(recovered)
                .ok()
                .filter(|doc| validate_root(doc.root_element()).is_ok());
            (project, Some(message))
        }
    }
}

fn validate_root(root: roxmltree::Node<'_, '_>) -> Result<(), String> {
    let name = root.tag_name().name();
    if name != "Project" {
        return Err(format!("root element `<{name}>` is not `<Project>`"));
    }
    if let Some(ns) = root
        .tag_name()
        .namespace()
        .filter(|ns| *ns != MSBUILD_NAMESPACE)
    {
        return Err(format!(
            "root element `<Project>` uses unrecognized XML namespace `{ns}`"
        ));
    }
    Ok(())
}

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
                open.push(
                    std::str::from_utf8(element.name().as_ref())
                        .unwrap_or_default()
                        .to_owned(),
                );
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
#[path = "recovery_tests.rs"]
mod tests;
