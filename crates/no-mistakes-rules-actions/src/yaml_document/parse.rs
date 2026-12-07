use super::number::is_yaml_number;
use super::{Document, Kind, Node};
use granit_parser::{Event, Parser, Placement, ScalarStyle, StructureStyle, Tag};

#[derive(Copy, Clone, Default)]
pub(super) struct ParseOptions {
    pub decode_scalars: bool,
    pub emit_comments: bool,
}

#[derive(Copy, Clone)]
pub(super) struct ParseFailure {
    pub complete_roots: usize,
    pub document_start: usize,
    pub error_line: usize,
}

pub(super) fn parse_internal(
    source: &str,
    options: ParseOptions,
) -> (Document, Option<ParseFailure>) {
    let mut document = Document::empty();
    let mut stack: Vec<usize> = Vec::new();
    let mut complete_roots = 0;
    let mut document_start = 1;
    let parser_options = granit_parser::options! { emit_comments: options.emit_comments };
    for event in Parser::new_from_str_with_options(source, parser_options) {
        let (event, span) = match event {
            Ok(pair) => pair,
            Err(error) => {
                let error_line = error.marker().line().max(1);
                let failure = ParseFailure {
                    complete_roots,
                    document_start,
                    error_line,
                };
                return (document, Some(failure));
            }
        };
        if let Event::Comment(_, placement) = event {
            if placement == Placement::Right {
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
            document_start = span.start.line();
            document.anchors.clear();
            stack.clear();
            continue;
        }
        if matches!(event, Event::DocumentEnd) {
            complete_roots = document.roots.len();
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
        let Some(built) = build_node(
            event,
            &document,
            options.decode_scalars || is_key,
            span.slice(source),
        ) else {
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
            merge_key: built.merge_key,
            explicit_tag: built.explicit_tag,
            primitive: built.primitive,
            raw: built.raw,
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
    (document, None)
}

struct BuiltNode {
    kind: Kind,
    anchor: usize,
    container: bool,
    flow: bool,
    scalar_style: Option<ScalarStyle>,
    merge_key: bool,
    explicit_tag: bool,
    primitive: Option<String>,
    raw: Option<String>,
}

fn build_node(
    event: Event<'_>,
    document: &Document,
    decode_scalar: bool,
    raw_slice: Option<&str>,
) -> Option<BuiltNode> {
    match event {
        Event::MappingStart(style, anchor, _) => Some(BuiltNode {
            kind: Kind::Mapping(Vec::new()),
            anchor,
            container: true,
            flow: style == StructureStyle::Flow,
            scalar_style: None,
            merge_key: false,
            explicit_tag: false,
            primitive: None,
            raw: None,
        }),
        Event::SequenceStart(style, anchor, _) => Some(BuiltNode {
            kind: Kind::Sequence(Vec::new()),
            anchor,
            container: true,
            flow: style == StructureStyle::Flow,
            scalar_style: None,
            merge_key: false,
            explicit_tag: false,
            primitive: None,
            raw: None,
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
                merge_key: (text == "<<" && style == ScalarStyle::Plain && tag.is_none())
                    || tag.as_deref().is_some_and(|tag| {
                        tag.suffix_in_namespace("tag:yaml.org,2002:").as_deref() == Some("merge")
                    }),
                explicit_tag: tag.is_some(),
                primitive,
                raw: (decode_scalar || anchor != 0).then(|| raw_slice.unwrap_or("").to_owned()),
            })
        }
        Event::Alias(anchor) => Some(BuiltNode {
            kind: Kind::Alias(*document.anchors.get(&anchor)?),
            anchor: 0,
            container: false,
            flow: false,
            scalar_style: None,
            merge_key: false,
            explicit_tag: false,
            primitive: None,
            raw: None,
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
