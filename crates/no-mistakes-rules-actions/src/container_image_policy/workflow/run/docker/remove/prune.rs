//! Bulk image pruning facts.

use super::super::{inline_value, unknown, DockerTarget, Fact};
use super::expand_operand;
use crate::shell_commands::{MaskedGitHubExpressions, Word};
use rustc_hash::FxHashMap;
/// Bulk pruning cannot prove which otherwise local images survive.
pub(in crate::container_image_policy::workflow::run) fn prune_fact(
    words: &[Word],
    start: usize,
    script: &MaskedGitHubExpressions<'_>,
    target: DockerTarget,
    env: &FxHashMap<String, String>,
) -> Vec<Fact> {
    let scan = scan_prune(&words[start..], script, env);
    if scan.help {
        return Vec::new();
    }
    let mut facts = Vec::new();
    if let Some(operand) = scan.unreadable_at {
        facts.push(unknown(words, start + operand, script));
    }
    if scan.all || scan.unreadable_at.is_some() {
        facts.push(Fact::Pruned { target });
    }
    facts
}

#[derive(Default)]
struct PruneScan {
    all: bool,
    help: bool,
    unreadable_at: Option<usize>,
}

fn scan_prune(
    words: &[Word],
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
) -> PruneScan {
    let mut scan = PruneScan::default();
    let mut index = 0;
    while let Some(word) = words.get(index) {
        let text = match prune_word(word, script, env) {
            Ok(text) => text,
            Err(()) => {
                scan.unreadable_at.get_or_insert(index);
                break;
            }
        };
        if text == "--" || !text.starts_with('-') || text == "-" {
            break;
        }
        if text.starts_with("--") {
            index += prune_long(&text, &mut scan).unwrap_or_else(|| {
                scan.unreadable_at.get_or_insert(index);
                0
            });
        } else {
            for flag in text[1..].chars() {
                match flag {
                    'a' => scan.all = true,
                    'f' => {}
                    'h' => scan.help = true,
                    _ => {
                        scan.unreadable_at.get_or_insert(index);
                        break;
                    }
                }
            }
            index += 1;
        }
        if scan.unreadable_at.is_some() {
            break;
        }
    }
    scan
}

fn prune_long(text: &str, scan: &mut PruneScan) -> Option<usize> {
    let (raw, inline) = inline_value(text);
    match raw {
        "--all" => {
            match inline {
                Some("0" | "f" | "F" | "FALSE" | "false" | "False") => {}
                Some("1" | "t" | "T" | "TRUE" | "true" | "True") | None => scan.all = true,
                Some(_) => return None,
            }
            Some(1)
        }
        "--force" if inline.is_none() => Some(1),
        "--help" if inline.is_none() => {
            scan.help = true;
            Some(1)
        }
        "--filter" => Some(if inline.is_some() { 1 } else { 2 }),
        _ => None,
    }
}

fn prune_word(
    word: &Word,
    script: &MaskedGitHubExpressions<'_>,
    env: &FxHashMap<String, String>,
) -> Result<String, ()> {
    let expanded = expand_operand(word, script, env)?;
    if expanded.len() == 1 {
        expanded.into_iter().next().ok_or(())
    } else {
        Err(())
    }
}
