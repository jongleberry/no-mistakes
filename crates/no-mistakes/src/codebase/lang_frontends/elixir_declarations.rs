use super::super::declaration_lines::{named_declarations, DeclarationLines};
use regex::Regex;
use std::sync::OnceLock;

pub(super) fn module_lines(source: &str) -> DeclarationLines {
    named_declarations(source, elixir_defmodule_re())
}

pub(super) fn add_short_names(lines: &mut DeclarationLines, names: Vec<String>) {
    for name in names {
        if let Some((_, tail)) = name.rsplit_once('.') {
            let line = lines[&name];
            lines
                .entry(tail.to_string())
                .and_modify(|previous| *previous = (*previous).min(line))
                .or_insert(line);
        }
    }
}

fn elixir_defmodule_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\bdefmodule\s+(?:Elixir\.)?([A-Z][A-Za-z0-9_]*(?:\.[A-Z][A-Za-z0-9_]*)*)")
            .expect("defmodule")
    })
}
