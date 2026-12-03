use super::{parse, Document};

impl Document {
    pub(crate) fn parse_single_with_scalars(source: &str) -> Result<Self, usize> {
        let (mut document, failure) = parse::parse_internal(
            source,
            parse::ParseOptions {
                decode_scalars: true,
                emit_comments: false,
            },
        );
        if let Some((_, line)) = failure {
            return Err(line);
        }
        match document.roots.as_slice() {
            [_] => {
                document.primitive_values = document
                    .nodes
                    .iter()
                    .enumerate()
                    .filter_map(|(id, node)| {
                        let text = node.primitive.as_deref()?;
                        let value = if text.eq_ignore_ascii_case("true") {
                            serde_yaml::Value::Bool(true)
                        } else if text.eq_ignore_ascii_case("false") {
                            serde_yaml::Value::Bool(false)
                        } else {
                            serde_yaml::Value::Number(text.parse().ok()?)
                        };
                        Some((id, value))
                    })
                    .collect();
                Ok(document)
            }
            [_, additional, ..] => Err(document.nodes[*additional].line),
            [] => Err(1),
        }
    }

    pub(crate) fn primitive_value(&self, id: usize) -> Option<&serde_yaml::Value> {
        self.primitive_values.get(&self.resolved_id(id))
    }
}
