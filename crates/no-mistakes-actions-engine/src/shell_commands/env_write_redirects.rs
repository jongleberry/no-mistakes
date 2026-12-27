//! Effective stdout routing for redirects on an environment-file write.

use super::{word, Text};
use tree_sitter::Node;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum StdoutWrite {
    Env,
    Other,
    Unknown,
}

#[derive(Clone, Copy)]
enum Target {
    Stdout,
    Stderr,
    Env,
    Other,
    Unknown,
}

pub(super) fn stdout_write(source: &Text, node: Node<'_>) -> StdoutWrite {
    let mut walk = node.walk();
    let redirects = node.children_by_field_name("redirect", &mut walk);
    let (mut fd1, mut fd2) = (Target::Stdout, Target::Stderr);
    for redirect in redirects.filter(|node| node.kind() == "file_redirect") {
        let (fd, op) = redirect_parts(source, redirect);
        let to_1 = fd.is_none_or(|fd| fd == "1");
        let to_2 = fd == Some("2");
        match op {
            Some(">&-") if to_1 => fd1 = Target::Other,
            Some(">&-") if to_2 => fd2 = Target::Other,
            Some(">&") => {
                let target = duplicate_target(source, redirect, fd1, fd2);
                if to_1 {
                    fd1 = target;
                } else if to_2 {
                    fd2 = target;
                }
            }
            Some("&>" | "&>>") => {
                let target = file_target(source, redirect, fd1, fd2);
                fd1 = target;
                fd2 = target;
            }
            Some(">" | ">>" | ">|") => {
                let target = file_target(source, redirect, fd1, fd2);
                if to_1 {
                    fd1 = target;
                } else if to_2 {
                    fd2 = target;
                }
            }
            _ => {}
        }
    }
    match fd1 {
        Target::Env => StdoutWrite::Env,
        Target::Unknown => StdoutWrite::Unknown,
        _ => StdoutWrite::Other,
    }
}

fn redirect_parts<'a>(source: &'a Text, redirect: Node<'a>) -> (Option<&'a str>, Option<&'a str>) {
    let (mut fd, mut op) = (None, None);
    for child in redirect.children(&mut redirect.walk()) {
        match child.kind() {
            "file_descriptor" => fd = Some(&source.text[child.byte_range()]),
            ">" | ">>" | ">|" | ">&" | ">&-" | "&>" | "&>>" => op = Some(child.kind()),
            _ => {}
        }
    }
    (fd, op)
}

fn file_target(source: &Text, redirect: Node<'_>, fd1: Target, fd2: Target) -> Target {
    let Some(destination) = redirect.child_by_field_name("destination") else {
        return Target::Unknown;
    };
    if destination.kind() == "process_substitution" {
        return Target::Unknown;
    }
    let destination = word::decode(source, destination);
    if is_github_env(destination.text()) {
        return Target::Env;
    }
    if !destination.literal {
        return Target::Unknown;
    }
    match destination.text() {
        "/dev/stdout" | "/dev/fd/1" | "/proc/self/fd/1" => fd1,
        "/dev/stderr" | "/dev/fd/2" | "/proc/self/fd/2" => fd2,
        _ => Target::Other,
    }
}

fn duplicate_target(source: &Text, redirect: Node<'_>, fd1: Target, fd2: Target) -> Target {
    let Some(destination) = redirect
        .child_by_field_name("destination")
        .map(|node| word::decode(source, node))
        .filter(|word| word.literal)
    else {
        return Target::Unknown;
    };
    match destination.text() {
        "1" => fd1,
        "2" => fd2,
        _ => Target::Unknown,
    }
}

pub(super) fn is_github_env(text: &str) -> bool {
    let name = text
        .strip_prefix("${")
        .and_then(|inner| inner.strip_suffix('}'))
        .or_else(|| text.strip_prefix('$'));
    name == Some("GITHUB_ENV") || text.contains("GITHUB_ENV")
}
