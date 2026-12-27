//! Ordered two-descriptor (`fd 1` / `fd 2`) state machine for shell
//! redirects so `2>&1 >&2 | sh` preserves piped output and `3>&1 >/dev/null >&3`
//! stays unknown.

use super::super::{word, Text};
use super::stage::{contains_printer, StageOutput};
use tree_sitter::Node;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FdTarget {
    Pipe,
    Stderr,
    File,
    Unknown,
}

pub(super) struct RedirectState {
    pub(super) fd1: FdTarget,
    pub(super) safe_file: bool,
    pub(super) unsafe_file: bool,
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

/// Another use of this filename can feed the printed command back to a shell.
pub(super) fn reused_destination(source: &Text, node: Node<'_>, dest: &super::Word) -> bool {
    let name = dest.text().strip_prefix("./").unwrap_or(dest.text());
    if name.is_empty() || source.text.match_indices(name).nth(1).is_none() {
        return false;
    }
    let mut root = node;
    while let Some(parent) = root.parent() {
        root = parent;
    }
    let mut pending = vec![root];
    while let Some(current) = pending.pop() {
        if current.kind() == "command"
            && super::words(source, current).iter().any(|word| {
                word.offset != dest.offset
                    && word.text().strip_prefix("./").unwrap_or(word.text()) == name
            })
        {
            return true;
        }
        pending.extend(current.named_children(&mut current.walk()));
    }
    false
}

fn file_dest(
    source: &Text,
    redirect: Node<'_>,
    fd1: FdTarget,
    fd2: FdTarget,
) -> (FdTarget, bool, bool) {
    let Some(dest_node) = redirect.child_by_field_name("destination") else {
        return (FdTarget::Unknown, false, true);
    };
    if dest_node.kind() == "process_substitution" {
        return (FdTarget::Unknown, false, true);
    }
    let dest = word::decode(source, dest_node);
    if dest.literal {
        return match dest.text() {
            "/dev/stdout" | "/dev/fd/1" | "/proc/self/fd/1" => (fd1, false, false),
            "/dev/stderr" | "/dev/fd/2" | "/proc/self/fd/2" => (fd2, false, false),
            "/dev/null" => (FdTarget::File, true, false),
            path if path.starts_with("/dev/fd/")
                || path.starts_with("/proc/self/fd/")
                || reused_destination(source, redirect, &dest) =>
            {
                (FdTarget::Unknown, false, true)
            }
            _ => (FdTarget::File, true, false),
        };
    }
    if matches!(
        dest.text(),
        "$GITHUB_STEP_SUMMARY" | "${GITHUB_STEP_SUMMARY}"
    ) {
        return (FdTarget::File, true, false);
    }
    (FdTarget::Unknown, false, true)
}

fn dup_dest(source: &Text, redirect: Node<'_>, fd1: FdTarget, fd2: FdTarget) -> FdTarget {
    let Some(dest) = redirect
        .child_by_field_name("destination")
        .map(|node| word::decode(source, node))
        .filter(|word| word.literal)
    else {
        return FdTarget::Unknown;
    };
    match dest.text() {
        "1" => fd1,
        "2" => fd2,
        _ => FdTarget::Unknown,
    }
}

pub(super) fn stdout_fd_state<'a>(
    source: &Text,
    redirects: impl Iterator<Item = Node<'a>>,
) -> RedirectState {
    let (mut fd1, mut fd2) = (FdTarget::Pipe, FdTarget::Stderr);
    let (mut safe_file, mut unsafe_file) = (false, false);
    for redirect in redirects.filter(|node| node.kind() == "file_redirect") {
        let (fd, op) = redirect_parts(source, redirect);
        let to_1 = fd.is_none_or(|d| d == "1");
        let to_2 = fd == Some("2");
        match op {
            Some(">&-") if to_1 => fd1 = FdTarget::File,
            Some(">&-") if to_2 => fd2 = FdTarget::File,
            Some(">&") => {
                let src = dup_dest(source, redirect, fd1, fd2);
                if to_1 {
                    fd1 = src;
                    unsafe_file |= src == FdTarget::Unknown;
                } else if to_2 {
                    fd2 = src;
                }
            }
            Some("&>" | "&>>") => {
                let (target, safe, bad) = file_dest(source, redirect, fd1, fd2);
                fd1 = target;
                fd2 = target;
                safe_file |= safe;
                unsafe_file |= bad;
            }
            Some(">" | ">>" | ">|") => {
                let (target, safe, bad) = file_dest(source, redirect, fd1, fd2);
                if to_1 {
                    fd1 = target;
                    safe_file |= safe;
                    unsafe_file |= bad;
                } else if to_2 {
                    fd2 = target;
                }
            }
            _ => {}
        }
    }
    RedirectState {
        fd1,
        safe_file,
        unsafe_file,
    }
}

pub(super) fn redirect_output<'a>(
    source: &Text,
    node: Node<'_>,
    redirects: impl Iterator<Item = Node<'a>>,
) -> Option<StageOutput> {
    match stdout_fd_state(source, redirects).fd1 {
        FdTarget::Pipe => None,
        FdTarget::Stderr | FdTarget::File => Some(StageOutput::Suppressed),
        FdTarget::Unknown => Some(if contains_printer(source, node) {
            StageOutput::Unread(source.slice(node.byte_range()))
        } else {
            StageOutput::None
        }),
    }
}
