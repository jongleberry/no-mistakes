use crate::check_runner::{self, CheckResults};
use serde::Serialize;
use std::io::{self, Write};

pub(super) fn print_check_json(results: &CheckResults) {
    print_check_flow(&check_runner::json_value(results));
}

fn print_check_flow(value: &serde_json::Value) {
    let mut stdout = io::stdout().lock();
    write_check_flow(&mut stdout, value).expect("writing check report to stdout succeeds");
}

fn write_check_flow(writer: &mut impl Write, value: &serde_json::Value) -> io::Result<()> {
    value.serialize(&mut serde_json::Serializer::with_formatter(
        &mut *writer,
        CheckJson,
    ))?;
    writer.write_all(b"\n")
}

struct CheckJson;

impl serde_json::ser::Formatter for CheckJson {
    fn write_string_fragment<W: Write + ?Sized>(
        &mut self,
        writer: &mut W,
        mut fragment: &str,
    ) -> io::Result<()> {
        // GitHub Actions and Azure Pipelines recognize command prefixes inside a log line.
        // JSON escaping keeps each prefix inert on the wire and intact when decoded.
        while let Some(index) = fragment.find(|ch| {
            matches!(ch, '#' | '\u{FEFF}' | '\u{FFFE}' | '\u{FFFF}')
                || no_mistakes::text::should_escape(ch)
        }) {
            let (before, rest) = fragment.split_at(index);
            writer.write_all(before.as_bytes())?;
            let ch = rest.chars().next().expect("matched character");
            match ch {
                '#' if no_mistakes::text::starts_with_workflow_command_prefix(rest) => {
                    writer.write_all(br"\u0023")?;
                }
                '#' => writer.write_all(b"#")?,
                _ => write!(writer, "\\u{:04x}", u32::from(ch))?,
            }
            fragment = &rest[ch.len_utf8()..];
        }
        writer.write_all(fragment.as_bytes())
    }
}

pub(super) fn print_check_yml(results: &CheckResults) {
    let mut stdout = io::stdout().lock();
    write_check_yml(&mut stdout, &check_runner::json_value(results))
        .expect("writing check report to stdout succeeds");
}

fn write_check_yml(writer: &mut impl Write, value: &serde_json::Value) -> io::Result<()> {
    let yaml = no_mistakes::cli::yaml_string(value);
    if no_mistakes::text::contains_workflow_command_prefix(&yaml)
        || yaml.lines().any(|line| line.trim_start().starts_with("::"))
    {
        // YAML accepts JSON flow syntax, whose quoted strings preserve escaped characters.
        write_check_flow(writer, value)
    } else {
        writeln!(writer, "{yaml}")
    }
}

#[cfg(test)]
mod tests;
