use super::{parse, Document, Kind, Node};
use granit_parser::ScalarStyle;
use serde_yaml::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SingleDocumentError {
    Empty,
    Syntax {
        document_start: usize,
        error_line: usize,
    },
    MultipleDocuments(usize),
}

impl SingleDocumentError {
    pub fn line(self) -> usize {
        match self {
            Self::Empty => 1,
            Self::Syntax { document_start, .. } => document_start,
            Self::MultipleDocuments(line) => line,
        }
    }

    pub fn syntax_line(self) -> usize {
        match self {
            Self::Empty | Self::MultipleDocuments(_) => 1,
            Self::Syntax { error_line, .. } => error_line,
        }
    }
}

impl Document {
    pub fn parse_single_with_scalars(source: &str) -> Result<Self, SingleDocumentError> {
        let (mut document, failure) = parse::parse_internal(
            source,
            parse::ParseOptions {
                decode_scalars: true,
                emit_comments: false,
            },
        );
        if let Some(failure) = failure {
            return Err(SingleDocumentError::Syntax {
                document_start: failure.document_start,
                error_line: failure.error_line,
            });
        }
        match document.roots.as_slice() {
            [_] => {
                document.primitive_values = document
                    .nodes
                    .iter()
                    .enumerate()
                    .filter_map(|(id, node)| workflow_scalar(node).map(|value| (id, value)))
                    .collect();
                Ok(document)
            }
            [_, additional, ..] => Err(SingleDocumentError::MultipleDocuments(
                document.nodes[*additional].line,
            )),
            [] => Err(SingleDocumentError::Empty),
        }
    }

    pub fn primitive_value(&self, id: usize) -> Option<&serde_yaml::Value> {
        self.primitive_values.get(&self.resolved_id(id))
    }
}

fn workflow_scalar(node: &Node) -> Option<Value> {
    if let Kind::String(text) = &node.kind {
        if node.scalar_style == Some(ScalarStyle::Plain)
            && !node.explicit_tag
            && padded_decimal(text)
        {
            return text
                .parse::<f64>()
                .ok()
                .map(|value| Value::Number(value.into()));
        }
        return None;
    }
    let text = node.primitive.as_deref()?;
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    if let Some((digits, radix)) = unsigned
        .strip_prefix("0x")
        .map(|digits| (digits, 16))
        .or_else(|| unsigned.strip_prefix("0o").map(|digits| (digits, 8)))
    {
        if unsigned.len() != text.len() {
            return (!node.explicit_tag).then(|| Value::String(text.to_owned()));
        }
        return u32::from_str_radix(digits, radix)
            .ok()
            .map(|number| Value::Number(i64::from(number as i32).into()));
    }
    if unsigned.starts_with("0b") {
        return (!node.explicit_tag).then(|| Value::String(text.to_owned()));
    }
    if text.eq_ignore_ascii_case("true") {
        Some(Value::Bool(true))
    } else if text.eq_ignore_ascii_case("false") {
        Some(Value::Bool(false))
    } else {
        text.parse().ok().map(Value::Number)
    }
}

fn padded_decimal(text: &str) -> bool {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    digits.len() > 1 && digits.starts_with('0') && digits.bytes().all(|byte| byte.is_ascii_digit())
}
