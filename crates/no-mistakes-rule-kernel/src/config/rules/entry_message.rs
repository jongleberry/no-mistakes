use super::RuleDef;
use serde_yaml::Value;

/// Puts the configured `message` of a rule entry in front of the generated text.
///
/// The generated text always stays: it holds the location detail, and it says
/// when a file could not be checked.
pub fn with_message(message: Option<&str>, generated: String) -> String {
    let Some(message) = message
        .map(str::trim_ascii)
        .filter(|message| !message.trim().is_empty() && !generated.starts_with(message))
    else {
        return generated;
    };
    let separator = if message.ends_with(['.', '!', '?', ':', ';']) {
        " "
    } else {
        ": "
    };
    format!("{message}{separator}{generated}")
}

impl RuleDef {
    pub fn with_message(&self, generated: String) -> String {
        with_message(self.message.as_deref(), generated)
    }

    /// Texts set inside `options`, such as a `message` on one banned path.
    pub fn option_messages(&self) -> Vec<&str> {
        let mut messages = Vec::new();
        collect(&self.options, &mut messages);
        messages
    }
}

fn collect<'a>(value: &'a Value, messages: &mut Vec<&'a str>) {
    match value {
        Value::Mapping(mapping) => {
            for (key, value) in mapping {
                match (key.as_str(), value.as_str()) {
                    (Some(key), Some(text)) if key == "message" || key.ends_with("Message") => {
                        if !text.trim().is_empty() {
                            messages.push(text.trim());
                        }
                    }
                    _ => collect(value, messages),
                }
            }
        }
        Value::Sequence(items) => {
            for item in items {
                collect(item, messages);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests;
