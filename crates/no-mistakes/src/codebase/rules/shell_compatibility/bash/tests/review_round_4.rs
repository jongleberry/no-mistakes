use super::super::analyze;

#[test]
fn glob_test_operands_shadowed_bracket_plain_unset_and_deferred_nounset() {
    let res = analyze(
        "set -u\nitems=()\nif [ x = x* ]; then items=(ready); else items=(); fi\n: > x\nif [ x = x* ]; then printf '%s\\n' \"${items[@]}\"; fi\n",
    );
    assert_eq!(res.unanalyzable.len(), 1);
    let quoted = analyze(
        "set -u\nitems=()\nif [ x = 'x*' ]; then items=(ready); else items=(); fi\nif [ x = 'x*' ]; then printf '%s\\n' \"${items[@]}\"; fi\n",
    );
    assert!(quoted.findings.is_empty());
    assert!(quoted.unanalyzable.is_empty());

    let res = analyze(
        "set -u\nturn_on=1\nturn_on() { set -u; }\nunset turn_on\nturn_on\na=()\n: \"${a[@]}\"\n",
    );
    assert_eq!(res.findings, vec![("a", 7)]);
    let res =
        analyze("turn_on=1\nturn_on() { set -u; }\nunset turn_on\nturn_on\na=()\n: \"${a[@]}\"\n");
    assert_eq!(res.findings, vec![("a", 6)]);
    let res = analyze(
        "wrap() { turn_on; }\nturn_on() { set -u; }\nfalse && unset -f wrap\nwrap\na=()\n: \"${a[@]}\"\n",
    );
    assert_eq!(res.findings, vec![("a", 6)]);
    let res = analyze(
        "wrap() { turn_on; }\nturn_on() { set -u; }\nunset -f wrap\nwrap\na=()\n: \"${a[@]}\"\n",
    );
    assert!(res.findings.is_empty());

    let res = analyze(
        "set -u\nfunction [ { return 1; }\nitems=()\n[ \"${#items[@]}\" -eq 0 ] && exit 1\n: \"${items[@]}\"\n",
    );
    assert_eq!(res.findings, vec![("items", 5)]);
    let res = analyze(
        "set -u\nfunction [ { return 1; }\nitems=()\nif [ \"${#items[@]}\" -eq 0 ]; then exit 1; fi\n: \"${items[@]}\"\n",
    );
    assert_eq!(res.findings, vec![("items", 5)]);
}

#[test]
fn conditional_local_line_continuation_brace_dynamic_read_break_zero_and_budget() {
    let res = analyze(
        "set -u\nflag=no\nitems=(ready)\nf() {\n  if [[ $flag == yes ]]; then\n    local -a items\n  fi\n  items=()\n}\nf\nprintf '%s\\n' \"${items[@]}\"\n",
    );
    assert_eq!(res.findings, vec![("items", 11)]);

    let res = analyze("set -u\nitems=()\nvalue=$( { :; }\\\n)\nprintf '%s\\n' \"${items[@]}\"\n");
    assert_eq!(res.findings, vec![("items", 5)]);

    let res = analyze(
        "set -u\nflag=no\ntarget=flag\nitems=()\nif [[ $flag == yes ]]; then items=(x); else items=(); fi\nread \"$target\"\nif [[ $flag == yes ]]; then\n  printf '%s\\n' \"${items[@]}\"\nfi\n",
    );
    assert_eq!(res.unanalyzable.len(), 1);

    let res = analyze(
        "set -u\nitems=()\nif [[ ${#items[@]} -eq 0 ]]; then\n  while :; do break 0; done\nfi\nprintf '%s\\n' \"${items[@]}\"\n",
    );
    assert_eq!(res.findings, vec![("items", 6)]);

    let mut script = String::from("set -u\nitems=(ok)\n");
    for i in 0..10 {
        script.push_str(&format!("f{i}() {{ f{}; f{}; }}\n", i + 1, i + 1));
    }
    script.push_str("f10() { :; }\nf0\n: \"${items[@]}\"\n");
    let res = analyze(&script);
    assert!(res.findings.is_empty());
    assert_eq!(res.unanalyzable.len(), 1);
}

#[test]
fn review_round_4_branch_and_region_coverage() {
    let res = analyze(concat!(
        "set -u\n",
        "items=()\n",
        "cont() { continue; }\n",
        "dyn_cont() { continue \"$n\"; }\n",
        "for x in a; do cont; dyn_cont; continue 0; continue \"$n\"; done\n",
        "cyc_a() { cyc_b; }\n",
        "cyc_b() { cyc_a; }\n",
        "false && unset -f cyc_a\n",
        "unset\n",
        "unset \"$dyn\"\n",
        "unset -v items\n",
        "unset -f --\n",
        "unset -- 'bad/name' stop-here\n",
        "dup=(1); unset dup dup\n",
        "f_sub() { ( cyc_a ); A=1; }\n",
        "f_cond_empty() { if cond; then items=(); fi; }\n",
        "f_cond_empty\n",
        "wrap_u() { dead_fn; }\n",
        "dead_fn() { items=(ok); }\n",
        "unset -f dead_fn\n",
        "wrap_u\n",
        ": \"${a[b[0]]=1}\" \"${#a[n++]}\" \"${!a[n++]}\" \"${a==1}\"\n",
        "if test 'a' = \"b\" && test a\\ b = $'c\\'d' && test x = x? && test x = [a]; then :; fi\n",
        "v=$( { :; }\\\r\n)\n",
        "1a[0]=x; a[b[0]]=x; a[0=x; a[]=x; a[i==0]+=y\n",
        "case \"$t\" in\n",
        "  a) : ;&\n",
        "  \"$((t=1))\") : ;;\n",
        "  *) : ;&\n",
        "  b) exit 1 ;;&\n",
        "esac\n",
        "case x in $((items[0]=1))) : ;; esac\n",
        "ok=(1); (( ok[0]=2 )); read; read -- flag; declare +A items\n",
        "f_case_local() { case x in a) local -a items ;; esac; cond && local b; local c >/dev/null; }\n",
        "printf '%s\\n' \"${items[@]}\"\n",
    ));
    assert!(!res.findings.is_empty() || !res.unanalyzable.is_empty());
    let _ = analyze("set -u\nw=$( { :; }\\x )\n");
    let _ = analyze("set -u\n: \"${a[0\"\n");
}

#[test]
fn review_round_5_subscript_quoted_test_shadows_dynamic_read_eval_nameref_and_continuations() {
    let res = analyze("set -u\nflag=''\nitems=()\nif [[ $flag == 1 ]]; then items=(x); else items=(); fi\nread 'sink[${flag:=1}]' <<< x\nif [[ $flag == 1 ]]; then\n  : \"${items[@]}\"\nfi\n");
    assert_eq!(res.unanalyzable.len(), 1);

    let res = analyze("set -u\nunset flag\nitems=()\nif [ '-v' flag ]; then items=(ready); else items=(); fi\nflag=yes\nif [ '-v' flag ]; then : \"${items[@]}\"; fi\n");
    assert_eq!(res.unanalyzable.len(), 1);

    let res = analyze("set -u\nbreak() { :; }\na=()\nfor x in one; do\n  break\n  a=(ok)\ndone\nprintf '%s\\n' \"${a[@]}\"\n");
    assert!(res.findings.is_empty() && res.unanalyzable.is_empty());

    let res = analyze("set -u\nfill() { items=(ready); } >/dev/null/no-file\nflag=yes\nitems=()\n[[ $flag == yes ]] && fill\n[[ $flag == yes ]] && : \"${items[@]}\"\n");
    assert_eq!(res.unanalyzable.len(), 1);

    let res = analyze("exit() { :; }\nunset -f exit\nset -u\nitems=()\n[[ ${#items[@]} -eq 0 ]] && exit\nprintf '%s\\n' \"${items[@]}\"\n");
    assert!(res.findings.is_empty() && res.unanalyzable.is_empty());

    let res = analyze("exit() { :; }\nfalse && unset -f exit\nset -u\nitems=()\n[[ ${#items[@]} -eq 0 ]] && exit\nprintf '%s\\n' \"${items[@]}\"\n");
    assert_eq!(res.findings, vec![("items", 6)]);

    let res = analyze("set -u\ngate=()\nbad=()\ntarget=gate\nread \"$target\" <<< ready\nif [[ ${#gate[@]} -gt 0 ]]; then : \"${bad[@]}\"; fi\n");
    assert_eq!(res.unanalyzable.len(), 1);

    let res = analyze("set -u\ngate=()\ntarget=gate\nread \"$target\" <<< ready\nbad=()\nif [[ ${#gate[@]} -gt 0 ]]; then : \"${bad[@]}\"; fi\n");
    assert_eq!(res.findings, vec![("bad", 6)]);

    let res = analyze("set -u\nshopt -s nocasematch\nunused() { shopt -u nocasematch; }\nITEMS=(ready)\nkey=ITEMS\nclear_items() {\n  case \"$key\" in items) unset \"$key\" ;; esac\n}\nclear_items\n: \"${ITEMS[@]}\"\n");
    assert_eq!(res.findings, vec![("ITEMS", 10)]);

    let res =
        analyze("set -u\nitems=()\n{ items=(ok); } \\\n  && :\nprintf '%s\\n' \"${items[@]}\"\n");
    assert!(res.findings.is_empty() && res.unanalyzable.is_empty());

    let res = analyze(
        "set -u\narr=()\n[[ ${#arr[@]} -eq 0 ]] && exit 1\neval 'arr=()'\n: \"${arr[@]}\"\n",
    );
    assert_eq!(res.unanalyzable.len(), 1);

    let res = analyze("set -u\narr=()\n[[ ${#arr[@]} -eq 0 ]] && exit 1\ndeclare -n ref=arr\nref=()\n: \"${arr[@]}\"\n");
    assert_eq!(res.unanalyzable.len(), 1);
}

#[test]
fn special_substring_offsets_and_expanded_variable_tests_keep_writes_uncertain() {
    let substring = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/shell-compatibility/compound-boundaries/special-substring-writes.sh"
    ));
    let expanded_test = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/shell-compatibility/compound-boundaries/expanded-variable-test-write.sh"
    ));
    for (source, lines) in [(substring, &[7, 11, 17][..]), (expanded_test, &[8][..])] {
        let result = analyze(source);
        assert!(result.findings.is_empty(), "{:?}", result.findings);
        let actual: Vec<_> = result
            .unanalyzable
            .iter()
            .filter(|(_, reason)| reason.contains("after arithmetic array write"))
            .map(|(line, _)| *line)
            .collect();
        assert_eq!(actual, lines);
    }
}

#[test]
fn deferred_redirection_and_named_length_use_their_own_facts() {
    let deferred = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/shell-compatibility/compound-boundaries/deferred-function-redirection.sh"
    ));
    let length = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/shell-compatibility/compound-boundaries/length-condition.sh"
    ));
    assert_eq!(analyze(deferred).findings, [("arr", 10)]);
    let length = analyze(length);
    assert!(length.findings.is_empty());
    assert!(length.unanalyzable.is_empty());
}

#[test]
fn unary_operands_and_dead_definitions_do_not_create_arithmetic_effects() {
    let unary = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/shell-compatibility/compound-boundaries/unary-arithmetic-looking-operand.sh"
    ));
    let unreachable = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/shell-compatibility/compound-boundaries/unreachable-function-redirection.sh"
    ));
    let result = analyze(unary);
    assert_eq!(result.findings, [("arr", 6)]);
    assert_eq!(result.unanalyzable.len(), 1);
    assert!(result.unanalyzable[0]
        .1
        .contains("after arithmetic array write"));

    let result = analyze(unreachable);
    assert!(result.findings.is_empty());
    assert!(result.unanalyzable.is_empty());
}

#[test]
fn in_word_arithmetic_writes_apply_before_later_array_references() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/shell-compatibility/compound-boundaries/in-word-arithmetic-order.sh"
    ));
    let result = analyze(source);
    assert_eq!(
        result.findings,
        [("before", 4), ("alias_before", 9), ("literal_before", 14)]
    );
    let actual: Vec<_> = result
        .unanalyzable
        .iter()
        .filter(|(_, reason)| reason.contains("after arithmetic array write"))
        .map(|(line, _)| *line)
        .collect();
    assert_eq!(actual, [6, 12, 16]);
}
