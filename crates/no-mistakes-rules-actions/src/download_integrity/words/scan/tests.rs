//! Every header spelling crossed with every body keeps the last argument whole.

use super::{run, Dialect};

const HEADERS: &[&str] = &[
    "f()",
    "f ()",
    "f( )",
    "f ( )",
    "function f",
    "function f()",
    "function f ()",
    "function f( )",
    "function f ( )",
];

const BODIES: &[&str] = &[
    "{ gzip --keep; }",
    "{\n  gzip --keep\n}",
    "{ (gzip a); gzip --keep; }",
    "( gzip --keep )",
    "(gzip --keep)",
    "(\n  gzip --keep\n)",
    "( g() (x); gzip --keep )",
    "( g() (gzip --keep) )",
    "( function g () (gzip --keep) )",
    "( (cd x); gzip --keep )",
    "( echo \\) ; gzip --keep )",
    "( case $x in a) y;; *) gzip --keep;; esac )",
    "( case $x in a) gzip --keep; esac)",
    "(case \"$x\" in (a) y;; b|c) z;; esac; gzip --keep)",
    "( case $x in a) case $y in b) z;; esac;; esac; gzip --keep )",
    "(\n  case $x in\n    a) y ;;\n  esac\n  gzip --keep\n)",
    "( echo case x in; gzip --keep )",
];

#[test]
fn every_header_and_body_keeps_the_last_argument() {
    for header in HEADERS {
        for body in BODIES {
            // Glued, the body must follow a `)` of the header.
            let mut separators = vec![" ", "\n"];
            if header.ends_with(')') {
                separators.push("");
            }
            for separator in separators {
                let script = format!("{header}{separator}{body}\ngzip --keep\n");
                let plain = Dialect::Plain { literal: false };
                let found: Vec<String> = run(&script, false, false, false, plain)
                    .commands
                    .iter()
                    .filter_map(|command| {
                        let at = command.words.iter().position(|word| word.text == "gzip")?;
                        let last = command.words[at..].last()?;
                        (command.words[at + 1].text != "a").then(|| last.text.clone())
                    })
                    .collect();
                assert_eq!(found, ["--keep", "--keep"], "{script}");
            }
        }
    }
}

/// An escaped operator character is an argument (or, where `\` is literal, a
/// separator of its own), so it never takes a part of the operator after it.
#[test]
fn an_escaped_operator_character_leaves_the_next_operator_whole() {
    for escaped in [";", "|", "&"] {
        for operator in ["&&", "||", "|&", "&", "|", ";", "\n"] {
            for space in ["", " "] {
                for (literal, strict) in
                    [(false, false), (false, true), (true, false), (true, true)]
                {
                    let script = format!("echo a\\{escaped}{operator}{space}tar -xf a.tar");
                    let found = run(&script, strict, false, false, Dialect::Plain { literal });
                    let read = found.commands.iter().any(|command| {
                        command.words.first().is_some_and(|word| word.text == "tar")
                    });
                    assert!(read, "{script:?}, literal: {literal}, strict: {strict}");
                }
            }
        }
    }
}
