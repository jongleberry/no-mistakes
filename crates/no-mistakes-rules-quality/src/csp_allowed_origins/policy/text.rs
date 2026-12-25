//! Reads server configuration: nginx, Apache, Caddy, `_headers` and any format
//! without a parser here. What these have in common is enough to say where a
//! value starts and ends, and a file name does not say which of them it is:
//!
//! - In `<name>: <policy>` without quotes, the value is the rest of the line. It
//!   goes on below after a `;` or `\` while the lines start with a directive.
//! - A line that starts with a directive is policy text as a whole.
//! - On other lines a value is a string, and [`quoted`] says where it ends.
//! - A header name holds until its value has ended. A `;`, a closing bracket, a
//!   variable in place of the value or a blank line also ends it.
use super::documents::template;
use super::value::{self, starts_with_directive};
use super::{CspPolicy, CspPolicySet};

mod header;
mod quoted;
pub(super) use header::HeaderName;

pub(super) fn parse_policies_from_text(text: &str) -> CspPolicySet {
    let text = template::fill(text);
    let mut reader = TextReader::default();
    let mut rest = &*text;
    while !rest.is_empty() {
        rest = reader.read_line(rest);
    }
    reader.end_header();
    reader.policies
}

#[derive(Default)]
struct TextReader {
    policies: CspPolicySet,
    /// The policies of the lines with a directive that belong together.
    block: Vec<CspPolicy>,
    /// The header whose value comes next.
    header: Option<HeaderName>,
    /// The value of `header` goes on while the lines start with a directive.
    goes_on: bool,
}

impl TextReader {
    /// Reads the first line of `text`, with the strings that start on it, and
    /// returns what follows.
    fn read_line<'a>(&mut self, text: &'a str) -> &'a str {
        let (line, below) = text.split_once('\n').unwrap_or((text, ""));
        let line = line.trim();
        if self.goes_on && !starts_with_directive(line) {
            self.goes_on = false;
            self.end_header();
        }
        if line.is_empty() {
            // A blank line separates a header name from an unrelated policy.
            self.end_header();
        } else if line.starts_with('#') || line.starts_with("//") {
            self.flush_block();
        } else if starts_with_directive(line) {
            self.add_line(line);
        } else if !self.read_header_line(line.trim_start_matches("- ")) {
            let (strings, end) = quoted::read(text, self.header.is_some());
            if strings.is_empty() {
                self.read_bare(line.trim_start_matches("- "));
            } else {
                self.read_strings(&text[..end], strings);
                return text[end..].strip_prefix('\n').unwrap_or_default();
            }
        }
        below
    }

    /// `<name>: <policy>`, where quotes are part of the policy. `value: <policy>`
    /// belongs to the header that is named above it.
    fn read_header_line(&mut self, line: &str) -> bool {
        let named = HeaderName::split(line).map(|(name, value)| (Some(name), value));
        let found = named.or_else(|| {
            // `header("<name>: <policy>")` is a string, and not such a line.
            let (name, value) = header::split_prefix(line)?;
            (!name.contains(['"', '\'', '`'])).then_some((None, value))
        });
        let Some((name, value)) = found.filter(|(_, value)| starts_with_directive(value)) else {
            return false;
        };
        self.flush_block();
        self.header = name.or(self.header);
        if value.ends_with([';', '\\']) {
            self.add_line(value);
            self.goes_on = true;
        } else {
            value::read(value, self.header, &mut self.policies);
            self.end_header();
        }
        true
    }

    fn read_strings(&mut self, text: &str, strings: Vec<quoted::Quoted>) {
        self.flush_block();
        let mut before = 0;
        let mut has_value = false;
        for string in strings {
            let between = &text[before..string.span.start];
            has_value &= !self.read_name(between);
            if header::ends_statement(between) {
                self.header = None;
            }
            if let Some(name) = HeaderName::of_word(&string.value) {
                self.header = Some(name);
                has_value = false;
            } else {
                has_value |= value::read(&string.value, self.header, &mut self.policies);
            }
            before = string.span.end;
        }
        has_value &= !self.read_name(&text[before..]);
        if has_value || header::ends_header(text.trim()) {
            self.end_header();
        }
    }

    /// A line without a string.
    fn read_bare(&mut self, line: &str) {
        let mut has_value = false;
        if let Some((name, value)) = header::split_prefix(line) {
            self.flush_block();
            self.read_name(name);
            self.read_name(value);
            has_value = value::read(value, self.header, &mut self.policies);
        } else {
            if HeaderName::last_in(line).is_some() {
                self.flush_block();
                self.read_name(line);
            }
            self.last_policy().parse_single_policy(line);
        }
        if has_value || header::ends_header(line) {
            self.end_header();
        }
    }

    /// Whether `text` names a header.
    fn read_name(&mut self, text: &str) -> bool {
        let name = HeaderName::last_in(text);
        self.header = name.or(self.header);
        name.is_some()
    }

    /// Nothing below belongs to a header that is named so far.
    fn end_header(&mut self) {
        self.flush_block();
        self.header = None;
    }

    /// A line that starts with a directive. A comma starts another policy.
    fn add_line(&mut self, line: &str) {
        for (index, part) in line.split(',').enumerate() {
            if index > 0 {
                self.block.push(CspPolicy::default());
            }
            self.last_policy().parse_single_policy(part);
        }
    }

    fn last_policy(&mut self) -> &mut CspPolicy {
        if self.block.is_empty() {
            self.block.push(CspPolicy::default());
        }
        let last = self.block.len() - 1;
        &mut self.block[last]
    }

    fn flush_block(&mut self) {
        let mut block = std::mem::take(&mut self.block);
        block.retain(|policy| !policy.is_empty());
        if !block.is_empty() {
            let report_only = self.header == Some(HeaderName::ReportOnly);
            self.policies.add(block, report_only);
            self.header = None;
        }
    }
}
