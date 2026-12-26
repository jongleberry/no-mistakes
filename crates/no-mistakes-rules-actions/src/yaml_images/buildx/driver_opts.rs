use crate::docker_build_secrets::secret_expr::expr_close;

/// Stands around the number of a hidden expression.
const MARK: char = '\u{1}';

/// The `driver-opts` of one builder node, as far as they concern its image.
#[derive(Default)]
pub(super) struct DriverOpts {
    pub(super) images: Vec<String>,
    /// Fields with an expression that may set `image=`.
    pub(super) unreadable: Vec<String>,
    /// `rootless` values that cannot be read as a literal boolean.
    pub(super) rootless_unreadable: Vec<String>,
    pub(super) rootless: bool,
}

impl DriverOpts {
    pub(super) fn names_no_image(&self) -> bool {
        self.images.is_empty() && self.unreadable.is_empty() && self.rootless_unreadable.is_empty()
    }

    /// The action passes each line as one `--driver-opt`, and buildx reads
    /// that as comma-separated `key=value` fields. A comma inside an
    /// expression is not a separator, so expressions are hidden for the split.
    pub(super) fn add(&mut self, line: &str) {
        let (text, hidden) = hide_expressions(line.trim());
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(false)
            .from_reader(text.as_bytes());
        for record in reader.records().flatten() {
            for field in &record {
                let pair = field.split_once('=');
                if pair.map_or(field, |(key, _)| key).contains(MARK) {
                    self.unreadable.push(restore(field.trim(), &hidden));
                    continue;
                }
                match pair {
                    Some(("image", value)) => self.images.push(restore(value.trim(), &hidden)),
                    Some(("rootless", value)) => self.add_rootless(value, &hidden),
                    _ => {}
                }
            }
        }
    }

    fn add_rootless(&mut self, value: &str, hidden: &[&str]) {
        let value = restore(value.trim(), hidden);
        if value.contains("${{") {
            self.rootless_unreadable.push(value);
        } else if let Some(rootless) = parse_bool(&value) {
            self.rootless = rootless;
        } else {
            self.rootless_unreadable.push(value);
        }
    }
}

/// Go's `strconv.ParseBool`, which buildx uses for `rootless`.
fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "1" | "t" | "T" | "TRUE" | "true" | "True" => Some(true),
        "0" | "f" | "F" | "FALSE" | "false" | "False" => Some(false),
        _ => None,
    }
}

/// Replaces each closed `${{ ... }}` span with a numbered placeholder.
fn hide_expressions(line: &str) -> (String, Vec<&str>) {
    let mut text = String::new();
    let mut hidden = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find("${{") {
        let Some(close) = expr_close(&rest[start + 3..]) else {
            break;
        };
        let end = start + 3 + close + 2;
        text.push_str(&rest[..start]);
        text.push_str(&format!("{MARK}{}{MARK}", hidden.len()));
        hidden.push(&rest[start..end]);
        rest = &rest[end..];
    }
    text.push_str(rest);
    (text, hidden)
}

fn restore(field: &str, hidden: &[&str]) -> String {
    hidden
        .iter()
        .enumerate()
        .fold(field.to_owned(), |text, (index, expression)| {
            text.replace(&format!("{MARK}{index}{MARK}"), expression)
        })
}

#[cfg(test)]
mod tests {
    use super::{parse_bool, DriverOpts};

    #[test]
    fn parses_go_bool_forms() {
        for value in ["1", "t", "T", "TRUE", "true", "True"] {
            assert_eq!(parse_bool(value), Some(true), "{value}");
        }
        for value in ["0", "f", "F", "FALSE", "false", "False"] {
            assert_eq!(parse_bool(value), Some(false), "{value}");
        }
        for value in ["yes", "no", "on", "off", ""] {
            assert_eq!(parse_bool(value), None, "{value}");
        }
    }

    #[test]
    fn rootless_false_stays_false() {
        let mut opts = DriverOpts::default();
        opts.add("rootless=false");
        assert!(!opts.rootless);
        assert!(opts.rootless_unreadable.is_empty());
    }

    #[test]
    fn rootless_expression_is_unreadable() {
        let mut opts = DriverOpts::default();
        opts.add("rootless=${{ matrix.rootless_mode }}");
        assert_eq!(
            opts.rootless_unreadable,
            ["${{ matrix.rootless_mode }}".to_owned()]
        );
        assert!(!opts.names_no_image());
    }
}
