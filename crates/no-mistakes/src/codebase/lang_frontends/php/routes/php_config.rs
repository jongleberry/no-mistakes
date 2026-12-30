use super::{children, literal, Node, Value};
// Routes::config accepts the same import maps as YAML. Keep computed
// values present as null so a dynamic prefix cannot become an absent one.
pub(super) fn config_value(node: Node<'_>, source: &str) -> Value {
    if node.kind() != "array_creation_expression" {
        return literal(node, source).map_or(Value::Null, |s| Value::String(s.into()));
    }
    let mut fields = serde_yaml::Mapping::new();
    for pair in children(node) {
        let mut parts = children(pair);
        if let (Some(key), Some(value)) = (parts.next(), parts.next()) {
            if let Some(key) = literal(key, source) {
                fields.insert(Value::String(key.into()), config_value(value, source));
            }
        }
    }
    Value::Mapping(fields)
}
