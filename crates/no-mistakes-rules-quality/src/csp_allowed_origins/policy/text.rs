use super::{CspPolicy, CspPolicySet};

mod header;
mod quoted;
pub(super) use header::HeaderName;

pub(super) fn parse_policies_from_text(text: &str) -> CspPolicySet {
    let mut reader = TextReader::default();
    for line in text.lines() {
        reader.read_line(line.trim());
        reader.report_only &= !header::ends_after_name(line);
    }
    reader.flush_block();
    reader.policies
}

#[derive(Default)]
struct TextReader {
    policies: CspPolicySet,
    block: CspPolicy,
    /// The next value belongs to a `Content-Security-Policy-Report-Only`
    /// header, which the browser does not enforce. The name can be on an
    /// earlier line than the value.
    report_only: bool,
}

impl TextReader {
    fn read_line(&mut self, line: &str) {
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            self.flush_block();
            // A blank line separates a header name from an unrelated policy.
            self.report_only &= !line.is_empty();
            return;
        }
        let quoted = quoted::fragments(line);
        if !quoted.is_empty() {
            self.flush_block();
            let mut before = 0;
            for (span, fragment) in quoted {
                self.read_name(&line[before..span.start]);
                self.read_name(fragment);
                self.read_value(fragment);
                before = span.end;
            }
            return;
        }
        if let Some((name, value)) = header::split_prefix(line) {
            self.flush_block();
            self.read_name(name);
            self.read_name(value);
            self.read_value(value);
            return;
        }
        if HeaderName::last_in(line).is_some() {
            self.flush_block();
            self.read_name(line);
        }
        self.block.parse_single_policy(line);
    }

    fn read_name(&mut self, text: &str) {
        if let Some(name) = HeaderName::last_in(text) {
            self.report_only = name == HeaderName::ReportOnly;
        }
    }

    fn read_value(&mut self, value: &str) {
        let policies = CspPolicy::parse_list(value);
        self.add(policies);
    }

    fn flush_block(&mut self) {
        let block = std::mem::take(&mut self.block);
        if !block.is_empty() {
            self.add(vec![block]);
        }
    }

    fn add(&mut self, policies: Vec<CspPolicy>) {
        if policies.is_empty() {
            return;
        }
        let report_only = std::mem::take(&mut self.report_only);
        self.policies.add(policies, report_only);
    }
}
