use super::{events, proven_output_names, Event};

fn output_names(run: &str) -> Vec<String> {
    let mut names = Vec::new();
    for event in events(run) {
        let Event::Write(write) = event else {
            continue;
        };
        if !names.contains(&write.name) {
            names.push(write.name);
        }
    }
    names
}

fn names(run: &str) -> Vec<String> {
    proven_output_names(run, "widgets.lock")
}

fn proven(script: &str) -> Vec<String> {
    let run = format!("digest=$(sha256sum widgets.lock)\n{script}\n");
    proven_output_names(&run, "widgets.lock")
}

#[test]
fn output_names_read_the_same_line_as_github_output() {
    let run = "digest=$(sha256sum widgets.lock | awk '{print $1}')\n\
               echo \"digest=${digest}\" >> \"$GITHUB_OUTPUT\"\n";
    assert_eq!(output_names(run), vec!["digest".to_string()]);
    assert!(output_names("echo \"digest=${digest}\"\n").is_empty());

    assert_eq!(
        output_names(
            "echo \"digest=${digest}\" >> \"$GITHUB_OUTPUT\"\n\
             echo \"digest=${digest}\" >> \"$GITHUB_OUTPUT\"\n\
             echo 'other=${other}' >> $GITHUB_OUTPUT\n\
             echo _extra=${extra} >> $GITHUB_OUTPUT\n\
             echo 1bad=${bad} >> $GITHUB_OUTPUT\n\
             echo digest >> $GITHUB_OUTPUT\n\
             printf name=1 >> $GITHUB_OUTPUT\n"
        ),
        vec![
            "digest".to_string(),
            "other".to_string(),
            "_extra".to_string(),
            "name".to_string()
        ]
    );
    assert_eq!(
        names(
            "digest=$(sha256sum widgets.lock | awk '{print $1}')\n\
             echo \"digest=${digest}\" >> \"$GITHUB_OUTPUT\"\n\
             echo \"other=$(cat widgets.lock)\" >> \"$GITHUB_OUTPUT\"\n"
        ),
        vec!["digest".to_string()]
    );
    assert!(names(
        "echo widgets.lock\n\
         digest=$(sha256sum orders.lock)\n\
         echo \"digest=${digest}\" >> $GITHUB_OUTPUT\n"
    )
    .is_empty());
    assert_eq!(
        output_names(
            "digest=$(sha256sum widgets.lock)\n\
             printf 'digest=%s\\n' \"$digest\" >> \"$GITHUB_OUTPUT\"\n\
             cat >> \"$GITHUB_OUTPUT\" <<EOF\n\
             extra=${digest}\n\
             EOF\n\
             {\n\
               echo \"brace=${digest}\"\n\
             } >> \"$GITHUB_OUTPUT\"\n"
        ),
        vec![
            "digest".to_string(),
            "extra".to_string(),
            "brace".to_string()
        ]
    );
}

#[test]
fn copied_and_backtick_digests_prove_output_names() {
    assert_eq!(
        names(
            "proven=$(sha256sum widgets.lock)\n\
             digest=$proven\n\
             quoted=\"$proven\"\n\
             tick=`sha256sum widgets.lock`\n\
             other=plain\n\
             echo \"digest=${digest}\" >> \"$GITHUB_OUTPUT\"\n\
             echo \"quoted=${quoted}\" >> \"$GITHUB_OUTPUT\"\n\
             echo \"tick=${tick}\" >> \"$GITHUB_OUTPUT\"\n\
             echo \"other=${other}\" >> \"$GITHUB_OUTPUT\"\n"
        ),
        vec![
            "digest".to_string(),
            "quoted".to_string(),
            "tick".to_string()
        ]
    );
}

#[test]
fn heredoc_and_brace_shapes_record_only_real_writes() {
    assert_eq!(
        output_names(
            "echoing=1 >> \"$GITHUB_OUTPUT\"\n\
             printfX=1 >> \"$GITHUB_OUTPUT\"\n\
             printf '1bad=%s' nope >> \"$GITHUB_OUTPUT\"\n\
             cat <<\n\
             cat >> \"$GITHUB_OUTPUT\" <<-EOF\n\
             \tkept=from-tab\n\
             \techo nested=1\n\
             \techo   \n\
             \tnote\n\
             \tEOF\n\
             cat >> \"$GITHUB_OUTPUT\" <<'END'\n\
             literal=1\n\
             END\n\
             cat <<EOF\n\
             ignored=1\n\
             EOF\n\
             cat >> \"$GITHUB_OUTPUT\" <<EOF\n\
             open=1\n"
        ),
        vec![
            "kept".to_string(),
            "nested".to_string(),
            "literal".to_string(),
            "open".to_string()
        ]
    );
    assert_eq!(
        output_names(
            "{\n\
               inner=$(sha256sum widgets.lock)\n\
               echo \"same=${inner}\" >> \"$GITHUB_OUTPUT\"\n\
               echo \"pending=${inner}\"\n\
               true\n\
             } >> \"$GITHUB_OUTPUT\"\n\
             {\n\
               echo \"dropped=${inner}\"\n\
             }\n\
             {\n\
               echo \"unclosed=${inner}\"\n"
        ),
        vec!["same".to_string(), "pending".to_string()]
    );
}

#[test]
fn reassignment_drops_a_stale_digest_and_keeps_an_earlier_copy() {
    assert!(names(
        "h=$(sha256sum widgets.lock)\n\
         h=constant\n\
         echo \"digest=$h\" >> \"$GITHUB_OUTPUT\"\n"
    )
    .is_empty());
    assert_eq!(
        names(
            "h=$(sha256sum widgets.lock)\n\
             digest=$h\n\
             h=constant\n\
             echo \"digest=${digest}\" >> \"$GITHUB_OUTPUT\"\n"
        ),
        vec!["digest".to_string()]
    );
}

#[test]
fn here_strings_and_arithmetic_shifts_do_not_swallow_output_writes() {
    assert_eq!(
        names(
            "digest=$(sha256sum widgets.lock)\n\
             cat <<< \"note\"\n\
             size=$((1<<3))\n\
             echo \"digest=$digest\" >> \"$GITHUB_OUTPUT\"\n"
        ),
        vec!["digest".to_string()]
    );
}

#[test]
fn a_self_expansion_keeps_the_proven_digest() {
    for rhs in [
        "\"$digest\"",
        "${digest}",
        "\"${digest%% *}\"",
        "\"${digest%%[[:space:]]*}\"",
        "\"${digest:0:16}\"",
        "\"${digest#*}\"",
        "${digest%%tail}",
        "${digest##tail}",
        "${digest%tail}",
        "${digest:0}",
        "\"${digest#*}\";",
    ] {
        let run = format!(
            "digest=$(sha256sum widgets.lock)\ndigest={rhs}\necho \"digest=$digest\" >> \"$GITHUB_OUTPUT\"\n"
        );
        assert_eq!(names(&run), vec!["digest".to_string()], "{rhs}");
    }
    assert!(names(
        "digest=$(sha256sum widgets.lock)\n\
         digest=\"${digest%% *} extra\"\n\
         kept=$digest\n\
         echo \"digest=$kept\" >> \"$GITHUB_OUTPUT\"\n"
    )
    .is_empty());
    assert_eq!(
        names(
            "digest=$(sha256sum widgets.lock)\n\
             other=\"${digest%% *}\"\n\
             echo \"digest=${digest}\" >> \"$GITHUB_OUTPUT\"\n"
        ),
        vec!["digest".to_string()]
    );
    assert!(names(
        "digest=$(sha256sum widgets.lock)\n\
         other=\"${digest%% *}\"\n\
         echo \"digest=$other\" >> \"$GITHUB_OUTPUT\"\n"
    )
    .is_empty());
    for rhs in [
        "constant",
        "$(cat widgets.lock)",
        "$(sha256sum orders.lock)",
        "\"${other%% *}\"",
        "\"prefix${digest}\"",
        "\"${digest%%}\"",
        "\"${digest:x}\"",
        "'${digest:0:16}'",
        "'$digest'",
    ] {
        let run = format!(
            "digest=$(sha256sum widgets.lock)\ndigest={rhs}\necho \"digest=$digest\" >> \"$GITHUB_OUTPUT\"\n"
        );
        assert!(names(&run).is_empty(), "{rhs}");
    }
    assert!(names(
        "digest=\"${digest%% *}\"\n\
         echo \"digest=$digest\" >> \"$GITHUB_OUTPUT\"\n"
    )
    .is_empty());
}

#[test]
fn an_output_path_variable_redirects_a_heredoc() {
    assert_eq!(
        names(
            "digest=$(sha256sum widgets.lock)\n\
             OUT=$GITHUB_OUTPUT\n\
             DEST=$OUT\n\
             cat <<EOF >> \"$DEST\"\n\
             digest=${digest}\n\
             EOF\n"
        ),
        vec!["digest".to_string()]
    );
    assert!(names(
        "digest=$(sha256sum widgets.lock)\n\
         OUT=$GITHUB_OUTPUT\n\
         OUT=elsewhere\n\
         echo \"digest=$digest\" >> \"$OUT\"\n"
    )
    .is_empty());
}

#[test]
fn an_output_variable_counts_only_as_a_redirect_target() {
    assert!(names(
        "digest=$(sha256sum widgets.lock)\n\
         OUT=$GITHUB_OUTPUT\n\
         echo \"$OUT\"\n\
         test -f \"$OUT\"\n\
         echo \"digest=$digest\" \"$OUT\"\n\
         echo \"digest=$digest\" \"note > $OUT\"\n\
         echo \"digest=$digest\" $((1>0))\n\
         echo \"digest=$digest\" > '$OUT'\n\
         echo \"digest=$digest\" > '${OUT}'\n\
         echo \"digest=$digest\" > 'orders.lock'\n\
         echo \"digest=$digest\" >&2\n\
         echo \"digest=$digest\" >& 2\n\
         echo \"digest=$digest\" >= \"$OUT\"\n\
         echo \"digest=$digest\" >\n\
         echo \"digest=$digest\" > \"\"\n\
         echo \"digest=$digest\" > \"$OUT\n\
         echo \"digest=$digest\" >> /tmp/orders\n\
         {\n\
         echo \"digest=$digest\"\n\
         } && test -f \"$OUT\"\n"
    )
    .is_empty());
    assert_eq!(
        names(
            "digest=$(sha256sum 2>&1 widgets.lock)\n\
             OUT=$GITHUB_OUTPUT\n\
             echo \"digest=$digest\" >> \"$OUT\"\n\
             echo \"digest=$digest\" > \"$OUT\"\n\
             echo \"digest=$digest\" >>\"$GITHUB_OUTPUT\"\n\
             echo \"digest=$digest\" >& \"$OUT\"\n\
             echo \"digest=$digest\" >&\"$OUT\"\n\
             echo \"digest=$digest\" >& $OUT\n\
             echo \"digest=$digest\" >> $OUT;\n\
             {\n\
             echo \"digest=$digest\"\n\
             } >> \"$OUT\"\n\
             cat <<EOF >> \"$OUT\"\n\
             digest=$digest\n\
             EOF\n"
        ),
        vec!["digest".to_string()]
    );
}

#[test]
fn group_redirect_applies_to_commands_that_do_not_redirect_stdout() {
    let digest = vec!["digest".to_string()];
    for script in [
        "{ echo \"digest=$digest\"; } >> \"$GITHUB_OUTPUT\"",
        "( echo \"digest=$digest\" ) >> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\"; }>>\"$GITHUB_OUTPUT\"",
        "(echo \"digest=$digest\")>>\"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\" 2>&1; } >> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\" 2>/tmp/orders; } >> \"$GITHUB_OUTPUT\"",
        "{ echo \"}; }\"; echo \"digest=$digest\"; } >> \"$GITHUB_OUTPUT\"",
        "{ echo '}; }'; echo \"digest=$digest\"; } >> \"$GITHUB_OUTPUT\"",
        "(\n  echo \"digest=$digest\"\n) >> \"$GITHUB_OUTPUT\"",
        "{\n  digest=$(sha256sum widgets.lock)\n  echo \"digest=$digest\"\n} >> \"$GITHUB_OUTPUT\"",
    ] {
        assert_eq!(proven(script), digest, "{script}");
    }
    assert_eq!(
        names("{ digest=$(sha256sum widgets.lock); echo \"digest=$digest\"; } >> \"$GITHUB_OUTPUT\"\n"),
        digest
    );
    for script in [
        "{ echo \"digest=$digest\"; }",
        "( echo \"digest=$digest\" )",
        "{ echo \"digest=$digest\"; } >> /tmp/orders",
        "( echo \"digest=$digest\" ) >> /tmp/orders",
        "{ echo \"digest=$digest\"; } >> '$GITHUB_OUTPUT'",
        "{ echo \"digest=$digest\"; } 2>&1",
        "{ echo \"digest=$digest\" > /tmp/orders; } >> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\" >&2; } >> \"$GITHUB_OUTPUT\"",
        "{echo \"digest=$digest\";} >> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\" | cat /tmp/orders; } >> \"$GITHUB_OUTPUT\"",
    ] {
        assert!(proven(script).is_empty(), "{script}");
    }
    assert_eq!(
        proven(
            "{ echo \"skip=1\"; } >> /tmp/orders\necho \"digest=$digest\" >> \"$GITHUB_OUTPUT\""
        ),
        digest
    );
}

#[test]
fn group_redirect_is_bound_before_the_body_runs() {
    let digest = vec!["digest".to_string()];
    for script in [
        "( echo \"digest=$digest\"\n) >> \"$GITHUB_OUTPUT\"",
        "{\n  echo \"digest=$digest\"\n} >> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\"; }; echo \"digest=$digest\" >> \"$GITHUB_OUTPUT\"",
        "{ out=$GITHUB_OUTPUT; echo \"digest=$digest\" >> \"$out\"; }",
        "{\n  {\n    echo \"digest=$digest\"\n  }\n} >> \"$GITHUB_OUTPUT\"",
        "(\n  {\n    echo \"digest=$digest\"\n  }\n) >> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\"; } >> \"$GITHUB_OUTPUT\" || echo \"other=1\"",
        "{ echo \"digest=$digest\" 2>> \"$GITHUB_OUTPUT\"; } >> \"$GITHUB_OUTPUT\"",
        "(\n  echo \"digest=$digest\"\n  true ) >> \"$GITHUB_OUTPUT\"",
        "{\n  echo \"digest=$digest\"; } >> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\"; } >> \"$GITHUB_OUTPUT\" | cat /tmp/orders",
        "(\n  echo \"keep ) text\"\n  echo \"digest=$digest\" ) >> \"$GITHUB_OUTPUT\"",
        "(\n  echo \"skip=1\"\n); echo \"digest=$digest\" >> \"$GITHUB_OUTPUT\"",
        "(\n  { echo \"digest=$digest\"; } >> \"$GITHUB_OUTPUT\"\n)",
    ] {
        assert_eq!(proven(script), digest, "{script}");
    }
    assert_eq!(
        names("digest=$(sha256sum widgets.lock)\n( digest=plain )\necho \"digest=$digest\" >> \"$GITHUB_OUTPUT\"\n"),
        digest
    );
    assert_eq!(
        names("{\n  digest=$(sha256sum widgets.lock | cut -d ' ' -f1)\n  echo \"digest=$digest\"\n} >> \"$GITHUB_OUTPUT\"\n"),
        digest
    );
    assert_eq!(
        names("{\n  digest=`sha256sum widgets.lock | cut -d ' ' -f1`\n  echo \"digest=$digest\"\n} >> \"$GITHUB_OUTPUT\"\n"),
        digest
    );
    assert_eq!(
        names("( digest=$(sha256sum widgets.lock); echo \"inner=$digest\" >> \"$GITHUB_OUTPUT\" )\necho \"outer=$digest\" >> \"$GITHUB_OUTPUT\"\n"),
        vec!["inner".to_string()]
    );
    for script in [
        "out=/tmp/orders\n{ out=$GITHUB_OUTPUT; echo \"digest=$digest\"; } >> \"$out\"",
        "{ echo \"digest=$digest\"; }; echo \"other=1\" >> \"$GITHUB_OUTPUT\"",
        "(\n  {\n    echo \"digest=$digest\"\n  } > /tmp/orders\n) >> \"$GITHUB_OUTPUT\"",
        "(\n  echo \"digest=$digest\" | cat /tmp/orders\n) >> \"$GITHUB_OUTPUT\"",
        "(\n  echo \"digest=$digest\" > /tmp/orders\n) >> \"$GITHUB_OUTPUT\"",
        "{\n  >> \"$GITHUB_OUTPUT\"\n  echo \"digest=$digest\"\n}",
        "{ echo \"digest=$digest\"; } | cat /tmp/orders",
        "{ echo \"digest=$digest\"; } 2>&1 | cat /tmp/orders",
        "(\n  ( echo \"digest=$digest\" ) 2>&1 | cat /tmp/orders\n) >> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\" 2>> \"$GITHUB_OUTPUT\"; } >> /tmp/orders",
        "{ echo \"digest=$digest\"",
        "( OUT=$GITHUB_OUTPUT )\necho \"digest=$digest\" >> \"$OUT\"",
        "{ cat /tmp/orders >> \"$GITHUB_OUTPUT\"; }",
        "{ echo \"digest=$digest\"; } >&2",
    ] {
        assert!(proven(script).is_empty(), "{script}");
    }
    assert!(names("digest=plain\n( digest=$(sha256sum widgets.lock) )\necho \"digest=$digest\" >> \"$GITHUB_OUTPUT\"\n").is_empty());
    assert!(names("digest=plain\n(\n  echo \"digest=$digest\"\n  digest=$(sha256sum widgets.lock)\n) >> \"$GITHUB_OUTPUT\"\n").is_empty());
    assert!(names("{\n  ( digest=$(sha256sum widgets.lock) )\n  echo \"digest=$digest\"\n} >> \"$GITHUB_OUTPUT\"\n").is_empty());
}

#[test]
fn group_parser_covers_quotes_nesting_and_descriptors() {
    let digest = vec!["digest".to_string()];
    for script in [
        "{ echo \"a\\\\b\"; { echo \"digest=$digest\"; }; } >> \"$GITHUB_OUTPUT\"",
        "( { echo \"a\\\\b\"; echo \"digest=$digest\"; } ) >> \"$GITHUB_OUTPUT\"",
        "(\n  { echo \"digest=$digest\"; } >> \"$GITHUB_OUTPUT\"\n)",
        "{\n  echo skip=1; { echo \"digest=$digest\"; } >> \"$GITHUB_OUTPUT\"\n}",
        "{\n  echo \"digest=$digest\" & } >> \"$GITHUB_OUTPUT\"",
        "{\n  echo skip && }\n  echo \"digest=$digest\"\n} >> \"$GITHUB_OUTPUT\"",
        "{\n  echo }\n  echo \"digest=$digest\"\n} >> \"$GITHUB_OUTPUT\"",
        "(\n  echo \"digest=$digest\" # )\n  echo \"say \\\"hi\\\"\" ) >> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\" $((1 + 2)) >> \"$GITHUB_OUTPUT\"; }",
        "{ echo \"digest=$digest\"; } 1>> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\"; } 01>> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\"; } > /tmp/orders >> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\"; } 2>> /tmp/orders >> \"$GITHUB_OUTPUT\"",
        "{\n  cat <<EOF >> \"$GITHUB_OUTPUT\"\ndigest=$digest\nEOF\n}",
        "{\n  cat <<EOF\ndigest=$digest\nEOF\n} >> \"$GITHUB_OUTPUT\"",
        "{\n  cat <<EOF > /tmp/orders >> \"$GITHUB_OUTPUT\"\ndigest=$digest\nEOF\n}",
        "{\n  cat <<EOF 2>> /tmp/orders\ndigest=$digest\nEOF\n} >> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\"; } >& \"$GITHUB_OUTPUT\"",
        "( echo \"digest=$digest\" ) >& \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\"; } >&\"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\"; } >> \"$GITHUB_OUTPUT\" >&1",
        "{ echo \"digest=$digest\"; } > /tmp/orders >& \"$GITHUB_OUTPUT\"",
        "{\n  cat <<EOF >& \"$GITHUB_OUTPUT\"\ndigest=$digest\nEOF\n}",
    ] {
        assert_eq!(proven(script), digest, "{script}");
    }
    for script in [
        "{\n  echo \"digest=$digest\"\n} | cat /tmp/orders",
        "{ echo \"digest=$digest\" >& 2; } >> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\" >&$fd; } >> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\" >&3; } >> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\" >&orders; } >> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\" >&1widgets.lock; } >> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\" >&2 > /tmp/orders; } >> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\"; } 2>> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\"; } 2> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\"; } 3> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\"; } 4294967296> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\"; } >> \"$GITHUB_OUTPUT\" > /tmp/orders",
        "{ echo \"digest=$digest\" ignored2>/tmp/orders; } >> \"$GITHUB_OUTPUT\"",
        "{ echo \"digest=$digest\" >= /tmp/orders; } >> \"$GITHUB_OUTPUT\"",
        "{\n  cat <<'EOF' >> \"$GITHUB_OUTPUT\"\ndigest=$digest\nEOF\n}",
        "{\n  cat <<EOF > \"$GITHUB_OUTPUT\" > /tmp/orders\ndigest=$digest\nEOF\n}",
        "{\n  cat <<EOF 2>> \"$GITHUB_OUTPUT\"\ndigest=$digest\nEOF\n}",
        "{ echo \"digest=$digest\"; } >&2",
        "{ echo \"digest=$digest\"; } >& 2",
        "{ echo \"digest=$digest\"; } 2>&1",
        "{ echo \"digest=$digest\"; } >& '$GITHUB_OUTPUT'",
        "{ echo \"digest=$digest\"; } >> \"$GITHUB_OUTPUT\" >&2",
        "{ echo \"digest=$digest\"; } >&",
        "{ echo \"digest=$digest\"; } >& \"$GITHUB_OUTPUT\" > /tmp/orders",
        "{\n  cat <<EOF >& '$GITHUB_OUTPUT'\ndigest=$digest\nEOF\n}",
    ] {
        assert!(proven(script).is_empty(), "{script}");
    }
    assert_eq!(
        names("{\n  cat <<EOF > /tmp/orders >> \"$GITHUB_OUTPUT\"\ndigest=$(sha256sum widgets.lock)\nEOF\n}"),
        digest
    );
    assert!(names("{\n  cat <<EOF >> \"$GITHUB_OUTPUT\" > /tmp/orders\ndigest=$(sha256sum widgets.lock)\nEOF\n}").is_empty());
}
