use super::number::is_yaml_number;
use super::{Document, Kind};
use granit_parser::{Event, ScalarStyle, StructureStyle, Tag};

pub(super) struct BuiltNode {
    pub kind: Kind,
    pub anchor: usize,
    pub container: bool,
    pub flow: bool,
    pub scalar_style: Option<ScalarStyle>,
    pub merge_key: bool,
    pub explicit_tag: bool,
    pub primitive: Option<String>,
    pub raw: Option<String>,
}

pub(super) fn build_node(
    event: Event<'_>,
    document: &Document,
    decode_scalar: bool,
    raw_slice: Option<&str>,
) -> Option<BuiltNode> {
    match event {
        Event::MappingStart {
            style,
            anchor_id: anchor,
            ..
        } => Some(BuiltNode {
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
        Event::SequenceStart {
            style,
            anchor_id: anchor,
            ..
        } => Some(BuiltNode {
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
        Event::Scalar {
            value: text,
            style,
            anchor_id: anchor,
            tag,
            ..
        } => {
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
                merge_key: (text == "<<" && style.is_plain() && tag.is_none())
                    || tag.as_deref().is_some_and(|tag| {
                        tag.suffix_in_namespace("tag:yaml.org,2002:").as_deref() == Some("merge")
                    }),
                explicit_tag: tag.is_some(),
                primitive,
                raw: (decode_scalar || anchor != 0).then(|| raw_slice.unwrap_or("").to_owned()),
            })
        }
        Event::Alias {
            anchor_id: anchor, ..
        } => Some(BuiltNode {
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
    if !style.is_plain() {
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
