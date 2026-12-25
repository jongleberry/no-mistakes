use super::output_syntax::{
    brace_open, command_assign, inline_assign, shell_assignment, strip_subst, unquote, var_ref,
};
use super::text::command_hashes_lockfile;
use crate::command_lex::heredoc::{line_opener, trimmed_body_lines};
use rustc_hash::FxHashSet;

pub(super) struct Write {
    pub(super) name: String,
    pub(super) value: String,
    pub(super) expand: bool,
}

pub(super) enum Event {
    Assign(String, String),
    Write(Write),
    BeginScope,
    EndScope,
}

pub(super) fn proven_output_names(run: &str, lockfile: &str) -> Vec<String> {
    let mut scopes: Vec<FxHashSet<String>> = vec![FxHashSet::default()];
    let mut names = Vec::new();
    for event in events(run) {
        match event {
            Event::BeginScope => {
                let next = scopes[scopes.len() - 1].clone();
                scopes.push(next);
            }
            Event::EndScope => {
                let keep = scopes.len().saturating_sub(1).max(1);
                scopes.truncate(keep);
            }
            Event::Assign(name, rhs) => {
                let keep = {
                    let vars = &scopes[scopes.len() - 1];
                    rhs_hashes(&rhs, vars, lockfile)
                        || (vars.contains(&name) && super::expand::same_name_expansion(&rhs, &name))
                };
                let last = scopes.len() - 1;
                let vars = &mut scopes[last];
                if keep {
                    vars.insert(name);
                } else {
                    vars.remove(&name);
                }
            }
            Event::Write(write) => {
                let vars = &scopes[scopes.len() - 1];
                if write.expand
                    && write_hashes(&write.value, vars, lockfile)
                    && !names.contains(&write.name)
                {
                    names.push(write.name);
                }
            }
        }
    }
    names
}

fn rhs_hashes(rhs: &str, vars: &FxHashSet<String>, lockfile: &str) -> bool {
    if let Some(cmd) = strip_subst(rhs) {
        return command_hashes_lockfile(cmd, lockfile);
    }
    expression_hashes(rhs, vars, lockfile)
}

fn write_hashes(value: &str, vars: &FxHashSet<String>, lockfile: &str) -> bool {
    expression_hashes(value, vars, lockfile)
        || super::expand::shortened(value).is_some_and(|name| vars.contains(name))
}

fn expression_hashes(value: &str, vars: &FxHashSet<String>, lockfile: &str) -> bool {
    let trimmed = value.trim().strip_suffix("\\n").unwrap_or(value.trim());
    if super::expand::wholly_single_quoted(trimmed) {
        return false;
    }
    let value = unquote(trimmed);
    if let Some(name) = var_ref(value) {
        return vars.contains(name);
    }
    strip_subst(value).is_some_and(|cmd| command_hashes_lockfile(cmd, lockfile))
}

pub(super) fn events(run: &str) -> Vec<Event> {
    let lines = super::shell_bash::strip_comments(run);
    let mut events = Vec::new();
    let mut outputs = FxHashSet::default();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index].trim();
        if !starts_group(line) {
            if let Some((document, quoted)) = line_opener(line) {
                let (body, consumed) = trimmed_body_lines(&lines[index + 1..], &document);
                if writes_output(line, &outputs) {
                    for line in body {
                        if let Some((name, value)) = inline_assign(line) {
                            events.push(Event::Write(Write {
                                name,
                                value,
                                expand: !quoted,
                            }));
                        }
                    }
                }
                index += consumed + 1;
                continue;
            }
        }
        if let Some(next) = super::group::consume(&lines, index, &mut events, &mut outputs) {
            index = next;
            continue;
        }
        if let Some((name, rhs)) = shell_assignment(line) {
            remember_assign(&mut events, &mut outputs, name, rhs);
        } else if writes_output(line, &outputs) {
            events.extend(command_assign(line).map(Event::Write));
        }
        index += 1;
    }
    events
}

fn starts_group(line: &str) -> bool {
    brace_open(line) || line.starts_with('(')
}

pub(super) fn remember_assign(
    events: &mut Vec<Event>,
    outputs: &mut FxHashSet<String>,
    name: String,
    rhs: String,
) {
    if output_path(&rhs, outputs) {
        outputs.insert(name.clone());
    } else {
        outputs.remove(&name);
    }
    events.push(Event::Assign(name, rhs));
}

fn output_path(rhs: &str, outputs: &FxHashSet<String>) -> bool {
    let rhs = unquote(rhs.trim().trim_end_matches(';').trim());
    match var_ref(rhs) {
        Some("GITHUB_OUTPUT") => true,
        Some(name) => outputs.contains(name),
        None => false,
    }
}

pub(super) fn writes_output(line: &str, outputs: &FxHashSet<String>) -> bool {
    super::shell_cmd::redirect_targets(line)
        .iter()
        .any(|target| output_path(target, outputs))
}

#[cfg(test)]
mod tests;
