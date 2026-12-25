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

#[test]
fn plain_subshells_keep_last_argument_and_leave_lookalikes_alone() {
    let plain = Dialect::Plain { literal: false };
    let last_arg = |script: &str| {
        run(script, false, false, false, plain)
            .commands
            .iter()
            .filter_map(|command| {
                let at = command.words.iter().position(|word| word.text == "tar")?;
                command.words[at..].last().map(|word| word.text.clone())
            })
            .collect::<Vec<_>>()
    };
    for script in [
        "(cd dist && tar -cf ../a.tar --verbose)",
        "(cd dist && tar -cf ../a.tar --verbose) > log",
        "(cd dist && tar -cf ../a.tar --verbose )",
        "(cd dist && tar -cf ../a.tar --verbose;)",
        "( (cd dist); tar -cf ../a.tar --verbose )",
        "true && (tar --verbose)",
        "if (tar --verbose); then :; fi",
        "! (tar --verbose)",
        "(tar --verbose > log)",
        "(case $x in a) tar --verbose;; esac)",
        "(case $x in a) tar --verbose; esac)",
        "if (( x > 0 )); then tar --verbose; fi",
        "[[ ( a == b ) ]] && tar --verbose",
    ] {
        assert_eq!(last_arg(script), ["--verbose"], "{script}");
    }
    for script in ["tar \"--verbose)\"", "tar '--verbose)'"] {
        assert_eq!(last_arg(script), ["--verbose)"], "{script}");
    }
    assert_eq!(last_arg("tar --verbose\\)"), ["--verbose\\)"]);
    assert_eq!(last_arg("tar \\( --verbose \\)"), ["\\)"]);
    let array = run("x=(a b)", false, false, false, plain);
    assert_eq!(
        array.commands[0]
            .words
            .iter()
            .map(|word| word.text.as_str())
            .collect::<Vec<_>>(),
        ["x=(a", "b)"]
    );
    assert_eq!(
        run("!(b)", false, false, false, plain).commands[0].words[0].text,
        "!(b)"
    );
    assert_eq!(
        run("echo $(( 1 + 2 ))", false, false, false, plain).commands[0].words[1].text,
        "$(( 1 + 2 ))"
    );
    assert_eq!(
        run(
            "diff <(tar --verbose) a",
            false,
            false,
            false,
            Dialect::Bourne
        )
        .process_substitutions
        .len(),
        1
    );
    assert_eq!(
        run("echo $(tar --verbose)", false, false, false, plain)
            .substitutions
            .len(),
        1
    );
    assert_eq!(
        last_arg("case $x in a) tar --verbose;; esac"),
        ["--verbose"]
    );
}
