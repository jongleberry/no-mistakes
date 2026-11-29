use super::{Document, Kind, Node};
use granit_parser::{Event, Parser, ScalarStyle, StructureStyle, Tag};

pub(super) fn parse_internal(
    source: &str,
    values: bool,
    comments: bool,
    lenient: bool,
) -> Option<Document> {
    let mut document = Document::empty();
    let mut stack: Vec<usize> = Vec::new();
    let options = granit_parser::options! { emit_comments: comments };
    for event in Parser::new_from_str_with_options(source, options) {
        let (event, span) = match event {
            Ok(pair) => pair,
            Err(_) if lenient => break,
            Err(_) => return None,
        };
        if let Event::Comment(..) = event {
            if comments {
                if let Some(raw) = span.slice(source) {
                    document
                        .comments
                        .entry(span.start.line())
                        .or_insert_with(|| raw.trim().to_owned());
                }
            }
            continue;
        }
        if let Event::DocumentStart(..) = event {
            document.anchors.clear();
            stack.clear();
            continue;
        }
        if matches!(event, Event::MappingEnd | Event::SequenceEnd) {
            if let Some(id) = stack.pop() {
                document.nodes[id].end_line = span.end.line();
            }
            continue;
        }
        let is_key = stack.last().is_some_and(|&parent| {
            matches!(&document.nodes[parent].kind, Kind::Mapping(children) if children.len() % 2 == 0)
        });
        let Some(built) = build_node(event, &document, values || is_key) else {
            continue;
        };
        let id = document.nodes.len();
        let line = span.tag_start().unwrap_or(span.start).line();
        let end_line = span.end.line();
        document.nodes.push(Node {
            kind: built.kind,
            line,
            end_line,
            flow: built.flow,
            scalar_style: built.scalar_style,
            primitive: built.primitive,
        });
        if built.anchor != 0 {
            document.anchors.insert(built.anchor, id);
        }
        if let Some(&parent) = stack.last() {
            if let Kind::Mapping(children) | Kind::Sequence(children) =
                &mut document.nodes[parent].kind
            {
                children.push(id);
            }
        } else {
            document.roots.push(id);
        }
        if built.container {
            stack.push(id);
        }
    }
    Some(document)
}

struct BuiltNode {
    kind: Kind,
    anchor: usize,
    container: bool,
    flow: bool,
    scalar_style: Option<ScalarStyle>,
    primitive: Option<String>,
}

fn build_node(event: Event<'_>, document: &Document, decode_scalar: bool) -> Option<BuiltNode> {
    match event {
        Event::MappingStart(style, anchor, _) => Some(BuiltNode {
            kind: Kind::Mapping(Vec::new()),
            anchor,
            container: true,
            flow: style == StructureStyle::Flow,
            scalar_style: None,
            primitive: None,
        }),
        Event::SequenceStart(style, anchor, _) => Some(BuiltNode {
            kind: Kind::Sequence(Vec::new()),
            anchor,
            container: true,
            flow: style == StructureStyle::Flow,
            scalar_style: None,
            primitive: None,
        }),
        Event::Scalar(text, style, anchor, tag) => {
            let (kind, primitive) = if decode_scalar || anchor != 0 {
                classify_scalar(&text, style, tag.as_deref())
            } else {
                (Kind::Other, None)
            };
            Some(BuiltNode {
                kind,
                anchor,
                container: false,
                flow: false,
                scalar_style: Some(style),
                primitive,
            })
        }
        Event::Alias(anchor) => Some(BuiltNode {
            kind: Kind::Alias(*document.anchors.get(&anchor)?),
            anchor: 0,
            container: false,
            flow: false,
            scalar_style: None,
            primitive: None,
        }),
        _ => None,
    }
}

fn classify_scalar(text: &str, style: ScalarStyle, tag: Option<&Tag>) -> (Kind, Option<String>) {
    if let Some(tag) = tag {
        match tag.core_suffix() {
            Some("bool" | "int" | "float") => return (Kind::Other, Some(text.to_owned())),
            Some("null") => return (Kind::Other, None),
            Some(_) => return (Kind::String(text.to_owned()), None),
            None => {}
        }
        // serde_yaml unwraps local custom tags and preserves implicit scalar types;
        // unknown global tags instead deserialize their scalar payload as strings.
        if tag.handle().chars().chain(tag.suffix().chars()).next() != Some('!') {
            return (Kind::String(text.to_owned()), None);
        }
    }
    if style != ScalarStyle::Plain {
        return (Kind::String(text.to_owned()), None);
    }
    classify_plain_scalar(text)
}

fn classify_plain_scalar(text: &str) -> (Kind, Option<String>) {
    match text {
        "" | "~" | "null" | "Null" | "NULL" => (Kind::Other, None),
        "true" | "True" | "TRUE" => (Kind::Other, Some("true".to_owned())),
        "false" | "False" | "FALSE" => (Kind::Other, Some("false".to_owned())),
        _ if is_yaml_number(text) => (Kind::Other, Some(text.to_owned())),
        _ => (Kind::String(text.to_owned()), None),
    }
}

fn is_yaml_number(text: &str) -> bool {
    if matches!(
        text,
        ".inf"
            | ".Inf"
            | ".INF"
            | "+.inf"
            | "+.Inf"
            | "+.INF"
            | "-.inf"
            | "-.Inf"
            | "-.INF"
            | ".nan"
            | ".NaN"
            | ".NAN"
    ) {
        return true;
    }
    if let Some(rest) = text.strip_prefix("0x") {
        return !rest.starts_with('+') && u128::from_str_radix(rest, 16).is_ok();
    }
    if let Some(rest) = text.strip_prefix("0o") {
        return !rest.starts_with('+') && u128::from_str_radix(rest, 8).is_ok();
    }
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    if unsigned.len() > 1
        && unsigned.starts_with('0')
        && unsigned.bytes().all(|byte| byte.is_ascii_digit())
    {
        return false;
    }
    let has_digit = unsigned.bytes().any(|byte| byte.is_ascii_digit());
    let valid_chars = unsigned
        .bytes()
        .all(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b'e' | b'E' | b'+' | b'-'));
    has_digit && valid_chars && text.parse::<f64>().is_ok_and(f64::is_finite)
}
