//! Reads a policy line by line, for files that have no one format to parse:
//! nginx, Apache and Caddy configuration, `_headers`, HTML, and templates of
//! JSON or YAML. [`super::documents`] parses the formats that hold data.
use super::{CspPolicy, CspPolicySet};

mod header;
mod quoted;
pub(super) use header::HeaderName;
use quoted::OpenQuote;

pub(super) fn parse_policies_from_text(text: &str) -> CspPolicySet {
    let mut reader = TextReader::default();
    for line in text.lines() {
        reader.read_line(line.trim());
    }
    reader.end_header();
    reader.policies
}

#[derive(Default)]
struct TextReader {
    policies: CspPolicySet,
    block: CspPolicy,
    /// The header whose value comes next. The browser does not enforce the
    /// value of `Content-Security-Policy-Report-Only`.
    header: Option<HeaderName>,
    /// The quote around a value of `header` that goes on below.
    open: Option<char>,
}

impl TextReader {
    fn read_line(&mut self, line: &str) {
        if line.is_empty() {
            // A blank line separates a header name from an unrelated policy.
            self.open = None;
            self.end_header();
        } else if let Some(quote) = self.open.take() {
            self.read_continued(line, quote);
        } else if line.starts_with('#') || line.starts_with("//") {
            self.flush_block();
        } else {
            self.read_start(line);
        }
    }

    /// A line inside a quoted value that starts on a line above.
    fn read_continued(&mut self, line: &str, quote: char) {
        let close = quoted::find_close(line, quote);
        let value = &line[..close.unwrap_or(line.len())];
        if HeaderName::last_in(value).is_some() {
            // The quote was not the start of a value.
            self.end_header();
            self.read_start(line);
            return;
        }
        self.block.parse_single_policy(value);
        let Some(close) = close else {
            self.open = Some(quote);
            return;
        };
        self.end_header();
        let rest = &line[close + quote.len_utf8()..];
        if HeaderName::last_in(rest).is_some() {
            self.read_start(rest);
        }
    }

    fn read_start(&mut self, line: &str) {
        let quoted = quoted::read(line);
        let open = quoted.open;
        let mut has_value = false;
        if !quoted.fragments.is_empty() {
            self.flush_block();
            let mut before = 0;
            for (span, fragment) in quoted.fragments {
                let between = &line[before..span.start];
                self.read_name(between);
                if header::ends_statement(between) {
                    self.header = None;
                }
                self.read_name(fragment);
                has_value |= self.read_value(fragment);
                before = span.end;
            }
            self.read_name(&line[before..open.map_or(line.len(), |open| open.at)]);
        } else if let (Some((name, value)), None) = (header::split_prefix(line), open) {
            self.flush_block();
            self.read_name(name);
            self.read_name(value);
            has_value = self.read_value(value);
        } else {
            if HeaderName::last_in(line).is_some() {
                self.flush_block();
                self.read_name(&line[..open.map_or(line.len(), |open| open.at)]);
            }
            if open.is_none() || self.header.is_none() {
                self.block.parse_single_policy(line);
            }
        }
        match open {
            Some(OpenQuote { quote, value, .. }) if self.header.is_some() && !has_value => {
                self.block.parse_single_policy(value);
                self.open = Some(quote);
            }
            _ if has_value || header::ends_header(line) => self.end_header(),
            _ => {}
        }
    }

    fn read_name(&mut self, text: &str) {
        if let Some(name) = HeaderName::last_in(text) {
            self.header = Some(name);
        }
    }

    /// Whether `value` holds a policy.
    fn read_value(&mut self, value: &str) -> bool {
        let policies = CspPolicy::parse_list(value);
        let has_value = !policies.is_empty();
        self.add(policies);
        has_value
    }

    /// Nothing below belongs to a header that is named so far.
    fn end_header(&mut self) {
        self.flush_block();
        self.header = None;
    }

    fn flush_block(&mut self) {
        let block = std::mem::take(&mut self.block);
        if !block.is_empty() {
            self.add(vec![block]);
            self.header = None;
        }
    }

    fn add(&mut self, policies: Vec<CspPolicy>) {
        let report_only = self.header == Some(HeaderName::ReportOnly);
        self.policies.add(policies, report_only);
    }
}
