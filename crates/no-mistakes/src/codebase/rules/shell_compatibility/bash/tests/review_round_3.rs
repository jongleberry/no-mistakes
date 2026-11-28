use super::analyze;

fn reports(source: &str, name: &str, line: usize) {
    let result = analyze(source);
    assert!(
        result
            .findings
            .iter()
            .any(|(found, found_line)| *found == name && *found_line == line),
        "findings={:?} unanalyzable={:?}",
        result.findings,
        result.unanalyzable
    );
}

fn quiet(source: &str) {
    let result = analyze(source);
    assert!(
        result.findings.is_empty() && result.unanalyzable.is_empty(),
        "findings={:?} unanalyzable={:?}",
        result.findings,
        result.unanalyzable
    );
}

#[test]
fn unsetting_one_element_keeps_the_length_guard_body_live() {
    reports(
        "set -u\ngate=(x y)\nbad=()\nunset 'gate[0]'\nif [[ ${#gate[@]} -gt 0 ]]; then\n  printf '%s\\n' \"${bad[@]}\"\nfi\n",
        "bad",
        6,
    );
}

#[test]
fn unsetting_the_whole_array_still_kills_the_length_guard_body() {
    quiet(
        "set -u\ngate=(x y)\nbad=()\nunset gate\nif [[ ${#gate[@]} -gt 0 ]]; then\n  printf '%s\\n' \"${bad[@]}\"\nfi\n",
    );
}

#[test]
fn case_arm_with_two_unset_targets_does_not_empty_either() {
    reports(
        "set -u\nleft=(x)\nright=(y)\nbad=()\ncase $1 in\n  left|right) unset \"$1\" ;;\nesac\nif [[ ${#left[@]} -gt 0 ]]; then\n  printf '%s\\n' \"${bad[@]}\"\nfi\n",
        "bad",
        9,
    );
}

#[test]
fn case_arm_with_a_glob_pattern_is_not_a_literal_unset_target() {
    reports(
        "set -u\nleft=(x)\nbad=()\ncase $1 in\n  left|l*) unset \"$1\" ;;\nesac\nif [[ ${#left[@]} -gt 0 ]]; then\n  printf '%s\\n' \"${bad[@]}\"\nfi\n",
        "bad",
        8,
    );
}

#[test]
fn scalar_read_into_an_empty_array_name_leaves_it_uncertain() {
    reports(
        "set -u\ngate=()\nbad=()\nread gate < input\nif [[ ${#gate[@]} -gt 0 ]]; then\n  printf '%s\\n' \"${bad[@]}\"\nfi\n",
        "bad",
        6,
    );
}

#[test]
fn declare_print_does_not_declare_a_local() {
    reports(
        "set -u\nitems=()\nf() {\n  declare -p items\n  printf '%s\\n' \"${items[@]}\"\n}\nf\n",
        "items",
        5,
    );
}

#[test]
fn mapfile_callback_effects_and_zero_input_safety() {
    reports(
        "set -u\nitems=(x)\nwipe() { items=(); }\nmapfile -c1 -C wipe lines <<< x\n: \"${items[@]}\"\n",
        "items",
        5,
    );
    reports(
        "set -u\nitems=()\nfill() { items=(x); }\nmapfile -c1 -C fill lines < /dev/null\n: \"${items[@]}\"\n",
        "items",
        5,
    );
    let res =
        analyze("set -u\nitems=(x)\nmapfile -c1 -C 'items=()' lines <<< x\n: \"${items[@]}\"\n");
    assert!(res.findings.is_empty());
    assert_eq!(res.unanalyzable.len(), 1);
    assert_eq!(res.unanalyzable[0].0, 4);
}

#[test]
fn repeated_local_declaration_preserves_existing_local_but_shadows_outer() {
    quiet("set -u\nf() {\n  local -a items=(x)\n  local -a items\n  : \"${items[@]}\"\n}\nf\n");
    reports(
        "set -u\nitems=(x)\nf() {\n  local -a items\n  : \"${items[@]}\"\n}\nf\n",
        "items",
        5,
    );
    reports(
        "set -u\nitems=(x)\nbad=()\nf() {\n  if cond; then\n    local -a items=(y)\n  fi\n  local -a items\n  if [[ ${#items[@]} -gt 0 ]]; then\n    : \"${bad[@]}\"\n  fi\n}\nf\n",
        "bad",
        10,
    );
}

#[test]
fn redirected_set_preserves_active_nounset() {
    reports(
        "set -u\nitems=()\nset +u > /nonexistent/path\n: \"${items[@]}\"\n",
        "items",
        4,
    );
}

#[test]
fn typeset_array_assignment_updates_state() {
    reports(
        "set -u\ngate=()\nbad=()\ntypeset -a gate=(x)\nif [[ ${#gate[@]} -gt 0 ]]; then\n  : \"${bad[@]}\"\nfi\n",
        "bad",
        6,
    );
    reports(
        "set -u\nitems=(x)\ntypeset -a items=()\n: \"${items[@]}\"\n",
        "items",
        4,
    );
}

#[test]
fn indexed_case_pattern_unset_widens_instead_of_emptying() {
    let res = analyze(
        "set -u\ngate=(x y)\nbad=()\ncase $target in\n  'gate[0]')\n    unset \"$target\"\n    if [[ ${#gate[@]} -gt 0 ]]; then\n      : \"${bad[@]}\"\n    fi\n    ;;\nesac\n",
    );
    assert!(res.findings.iter().any(|&(n, l)| n == "bad" && l == 8));
}

#[test]
fn indexed_assignment_subscript_arithmetic_invalidates_condition() {
    let res = analyze(
        "set -u\nn=0\nitems=()\nif [[ $n -eq 0 ]]; then\n  items=(x)\nfi\narr[n++]=1\nif [[ $n -eq 0 ]]; then\n  : \"${items[@]}\"\nfi\n",
    );
    assert!(res.findings.is_empty());
    assert_eq!(res.unanalyzable.len(), 1);
    assert_eq!(res.unanalyzable[0].0, 9);
}

#[test]
fn for_loop_with_literal_item_populates_loop_var_in_body() {
    reports(
        "set -u\ngate=()\nbad=()\nfor gate in a b; do\n  if [[ ${#gate[@]} -gt 0 ]]; then\n    : \"${bad[@]}\"\n  fi\ndone\n",
        "bad",
        6,
    );
    reports(
        "set -u\nitems=()\nfor items in a \"${items[@]}\"; do\n  : \"${items[@]}\"\ndone\n",
        "items",
        3,
    );
}

#[test]
fn read_array_mode_ignores_positional_scalars_and_subscripts() {
    quiet(
        "set -u\ngate=()\nbad=()\nread -a arr gate < input\nif [[ ${#gate[@]} -gt 0 ]]; then\n  : \"${bad[@]}\"\nfi\n",
    );
    quiet(
        "set -u\ngate=()\nbad=()\nread -a 'gate[0]' < input\nif [[ ${#gate[@]} -gt 0 ]]; then\n  : \"${bad[@]}\"\nfi\n",
    );
    reports(
        "set -u\ngate=()\nbad=()\nread 'gate[0]' < input\nif [[ ${#gate[@]} -gt 0 ]]; then\n  : \"${bad[@]}\"\nfi\n",
        "bad",
        6,
    );
}

#[test]
fn nested_multiline_double_parens_stay_linear() {
    let mut script = String::from("#!/bin/bash\nset -u\n");
    for _ in 0..400 {
        script.push_str("((\n");
    }
    script.push_str("1\n");
    for _ in 0..400 {
        script.push_str("))\n");
    }
    let _ = analyze(&script);
}

#[test]
fn untracked_copy_source_stays_uncertain_not_empty() {
    reports(
        "set -u\nsource[0]=x\ngate=(\"${source[@]}\")\nbad=()\nif [[ ${#gate[@]} -gt 0 ]]; then : \"${bad[@]}\"; fi\n",
        "bad",
        5,
    );
}

#[test]
fn forward_referenced_function_effects_resolve_at_call_site() {
    reports(
        "outer() { turn_on_nounset; }\nturn_on_nounset() { set -u; }\na=()\nouter\nprintf '%s\\n' \"${a[@]}\"\n",
        "a",
        5,
    );
    quiet(
        "outer() { turn_on_nounset; }\na=()\nouter\nturn_on_nounset() { set -u; }\nprintf '%s\\n' \"${a[@]}\"\n",
    );
    reports(
        "set -u\nitems=(x)\nouter() { wipe; }\nwipe() { items=(); }\nouter\n: \"${items[@]}\"\n",
        "items",
        6,
    );
    reports(
        "turn_on_nounset() { deep; }\nouter() { turn_on_nounset; }\ndeep() { set -u; }\na=()\nouter\n: \"${a[@]}\"\n",
        "a",
        6,
    );
}

#[test]
fn builtin_unset_removes_function_exit_summary() {
    reports(
        "set -u\nstop_here() { exit 1; }\na=()\nbuiltin unset -f stop_here\n[[ ${#a[@]} -eq 0 ]] && stop_here\n: \"${a[@]}\"\n",
        "a",
        6,
    );
}

#[test]
fn brace_group_on_left_of_and_or_keeps_writes() {
    quiet("set -u\na=()\n{ a=(ready); } && :\nprintf '%s\\n' \"${a[@]}\"\n");
    quiet("set -u\na=()\n{ a=(ready); } || :\nprintf '%s\\n' \"${a[@]}\"\n");
    reports(
        "set -u\na=()\n{ a=(ready); } | cat\nprintf '%s\\n' \"${a[@]}\"\n",
        "a",
        4,
    );
}

#[test]
fn quoted_zero_in_numeric_length_guard_protects_expansion() {
    quiet("set -u\na=()\n[ \"${#a[@]}\" -eq '0' ] && exit\nprintf '%s\\n' \"${a[@]}\"\n");
    quiet("set -u\na=()\n[[ \"${#a[@]}\" -gt \"0\" ]] || exit\nprintf '%s\\n' \"${a[@]}\"\n");
    reports(
        "set -u\na=()\n[ \"${#a[@]}\" -eq \"$z\" ] && exit\nprintf '%s\\n' \"${a[@]}\"\n",
        "a",
        4,
    );
}

#[test]
fn case_insensitive_unset_keeps_other_case_live() {
    reports(
        "set -u\nITEMS=(x)\nbad=()\nnormalized=\"${target,,}\"\ncase \"$normalized\" in\n  items) unset \"$target\" ;;\nesac\nif [[ ${#ITEMS[@]} -gt 0 ]]; then\n  : \"${bad[@]}\"\nfi\n",
        "bad",
        9,
    );
}

#[test]
fn coproc_bodies_do_not_promote_parent_facts() {
    reports(
        "set -u\nitems=()\ncoproc {\n  [[ ${#items[@]} -gt 0 ]] || exit 1\n}\nprintf '%s\\n' \"${items[@]}\"\n",
        "items",
        6,
    );
    reports(
        "set -u\nitems=()\ncoproc MYPROC {\n  [[ ${#items[@]} -gt 0 ]] || exit 1\n}\nprintf '%s\\n' \"${items[@]}\"\n",
        "items",
        6,
    );
    reports(
        "set -u\nitems=()\ncoproc if true; then\n  [[ ${#items[@]} -gt 0 ]] || exit 1\nfi\nprintf '%s\\n' \"${items[@]}\"\n",
        "items",
        6,
    );
    reports(
        "set -u\nitems=()\ncoproc (( x++ ))\ncoproc MYPROC (( x++ ))\ncoproc ( items=(x) )\ncoproc [[ ${#items[@]} -gt 0 ]]\ncoproc echo hi\ncoproc case x in a) : ;; esac\nprintf '%s\\n' \"${items[@]}\"\n",
        "items",
        9,
    );
}

#[test]
fn case_pattern_arith_export_quoted_test_and_ansi_quotes() {
    let res = analyze(
        "set -u\nflag=0\nitems=()\nif [[ $flag -eq 0 ]]; then\n  items=(x)\n  case x in $((flag=1))) : ;; esac\nfi\nif [[ $flag -eq 0 ]]; then\n  : \"${items[@]}\"\nfi\n",
    );
    assert_eq!(res.unanalyzable.len(), 1);
    assert_eq!(res.unanalyzable[0].0, 9);

    let res = analyze(
        "set -u\nflag=0\nitems=()\nif [[ $flag -eq 0 ]]; then items=(x); fi\nexport flag=1\nif [[ $flag -eq 0 ]]; then : \"${items[@]}\"; fi\n",
    );
    assert_eq!(res.unanalyzable.len(), 1);
    quiet("set -u\nflag=0\nitems=()\nif [[ $flag -eq 0 ]]; then items=(x); fi\nexport flag\nexport -p\nif [[ $flag -eq 0 ]]; then : \"${items[@]}\"; fi\n");

    let res = analyze(
        "set -u\nitems=()\nif [ '-f' /tmp/a ]; then items=(x); fi\nif [ '-f' /tmp/a ]; then : \"${items[@]}\"; fi\n",
    );
    assert_eq!(res.unanalyzable.len(), 1);

    let res = analyze(
        "set -u\nflag=a\nitems=()\nif [[ $'x\\'y'$flag == \"x'ya\" ]]; then items=(x); fi\nflag=b\nif [[ $'x\\'y'$flag == \"x'ya\" ]]; then : \"${items[@]}\"; fi\n",
    );
    assert_eq!(res.unanalyzable.len(), 1);
}

#[test]
fn pending_call_order_locals_conditional_unset_and_cycles() {
    reports(
        "set -u\nwrap() { fill; items=(); }\nfill() { items=(x); }\nitems=()\nwrap\n: \"${items[@]}\"\n",
        "items",
        6,
    );
    quiet(
        "set -u\nwrap() { items=(); fill; }\nfill() { items=(x); }\nitems=()\nwrap\n: \"${items[@]}\"\n",
    );
    quiet(
        "set -u\nwrap() { wipe; items=(x); }\nwipe() { items=(); }\nitems=(x)\nwrap\n: \"${items[@]}\"\n",
    );
    reports(
        "set -u\nwrap() { local items; fill; }\nfill() { items=(x); }\nitems=()\nwrap\n: \"${items[@]}\"\n",
        "items",
        6,
    );
    reports(
        "wrap() { enable; }\nenable() { set -u; }\ncond && unset -f enable\na=()\nwrap\n: \"${a[@]}\"\n",
        "a",
        6,
    );
    quiet(
        "wrap() { enable; }\nenable() { set -u; }\nunset -f enable\na=()\nwrap\n: \"${a[@]}\"\n",
    );
    reports(
        "set -u\nitems=(x)\na() { b; }\nb() { a; }\na\nwrap() { if cond; then drop; fi; mapfile -c1 -C wipe lines <<< x; }\ndrop() { unset -f other; unset \"$dyn\"; }\nwipe() { items=(); }\nwrap\n: \"${items[@]}\"\n",
        "items",
        10,
    );
    quiet("set -u\nitems=(x)\n( f() { :; } )\nf() { :; }\n: \"${items[@]}\"\n");
}

#[test]
fn loop_replay_retains_earlier_definite_hits_and_minor_edge_fixes() {
    reports(
        "set -u\na=()\nwhile cond; do\n  if [[ $flag == 1 ]]; then\n    : \"${a[@]}\"\n  fi\n  a=(x)\ndone\n",
        "a",
        5,
    );
    reports(
        "set -u\ngate=($var)\nbad=()\nif [[ ${#gate[@]} -gt 0 ]]; then : \"${bad[@]}\"; fi\n",
        "bad",
        4,
    );
    quiet(
        "set -u\nitems=(x)\nbad=()\nif cond; then\n  if [[ ${#items[@]} -gt 0 ]]; then exit 1; fi\nelse\n  bad=(y)\nfi\n: \"${bad[@]}\"\n",
    );
    quiet(
        "set -u\nitems=(x)\na=()\nif [[ ${#items[@]} -gt 0 ]]; then a=(ready); fi\n: \"${a[@]}\"\n",
    );
    reports(
        "set -u\nITEMS=(x)\nbad=()\nshopt -s nocasematch\ncase \"$t\" in\n  items) unset \"$t\" ;;\nesac\nif [[ ${#ITEMS[@]} -gt 0 ]]; then : \"${bad[@]}\"; fi\n",
        "bad",
        8,
    );
    let res = analyze(
        "set -u\nFLAG=1\nitems=()\nif [[ $FLAG -eq 1 ]]; then items=(x); fi\nslot[FLAG=0]=x\nif [[ $FLAG -eq 1 ]]; then : \"${items[@]}\"; fi\n",
    );
    assert_eq!(res.unanalyzable.len(), 1);
    reports(
        "set -u\ngate=()\nbad=()\nfor gate in $dyn; do\n  if [[ ${#gate[@]} -gt 0 ]]; then : \"${bad[@]}\"; fi\ndone\n",
        "bad",
        5,
    );
    reports(
        "set -u\na=()\ncond && ! case x in *) a=(x) ;; esac\n: \"${a[@]}\"\n",
        "a",
        4,
    );
    reports(
        "set -u\nitems=(x)\n( f() { :; } )\nlocal_test() { local a; local -a a; : \"${a[@]}\"; }\nlocal_test\nA=1 slot[n++]=2\ndeclare 'slot[m++]=1'\nunset 'slot[k++]'\nread 'slot[j++]' <<< x\nmapfile -c1 -C \"$cb\" lines <<< x\n",
        "a",
        4,
    );
}

#[test]
fn element_unset_in_fn_param_assign_loop_jumps_and_fn_names() {
    reports(
        "set -u\nitems=(one)\nerase_first() { unset 'items[0]'; }\nerase_first\n: \"${items[@]}\"\n",
        "items",
        5,
    );
    let res = analyze(
        "set -u\nFLAG=${1:-yes}\nitems=()\n[[ $FLAG == yes ]] && items=(one)\nunset 'items[0]'\n[[ $FLAG == yes ]] && printf '%s\\n' \"${items[@]}\"\n",
    );
    assert_eq!(res.unanalyzable.len(), 1);
    let res = analyze(
        "set -u\nflag=\nif [[ $flag == yes ]]; then items=(ready); else items=(); fi\n: \"${flag:=yes}\"\nif [[ $flag == yes ]]; then printf '%s\\n' \"${items[@]}\"; fi\n",
    );
    assert_eq!(res.unanalyzable.len(), 1);
    reports(
        "set -u\nstop() { break; }\nitems=()\nif [[ ${#items[@]} -eq 0 ]]; then\n  while true; do stop; done\nfi\nprintf '%s\\n' \"${items[@]}\"\n",
        "items",
        7,
    );
    reports(
        "set -u\nfunction stop-here { exit 1; }\nunset -f stop-here\nitems=()\n[[ ${#items[@]} -eq 0 ]] && stop-here\nprintf '%s\\n' \"${items[@]}\"\n",
        "items",
        6,
    );
    reports(
        "set -u\nitems=()\nensure-items() { [[ ${#items[@]} -gt 0 ]] || exit 1; }\nprintf '%s\\n' \"${items[@]}\"\n",
        "items",
        4,
    );
    reports(
        "set -u\nlevels=2\nitems=()\nif [[ ${#items[@]} -eq 0 ]]; then\n  while :; do\n    while :; do break \"$levels\"; done\n  done\nfi\nprintf '%s\\n' \"${items[@]}\"\n",
        "items",
        9,
    );
    reports(
        "set -u\ngate=()\nbad=()\nmaybe_fill() {\n  if [[ $FLAG == yes ]]; then gate=(); else gate=(ready); fi\n}\nmaybe_fill\nif [[ ${#gate[@]} -gt 0 ]]; then : \"${bad[@]}\"; fi\n",
        "bad",
        8,
    );
    reports(
        "set -u\nFLAG=no\ngate[0]=ready\nbad=()\n[[ $FLAG == yes ]] && gate=()\nif [[ ${#gate[@]} -gt 0 ]]; then : \"${bad[@]}\"; fi\n",
        "bad",
        6,
    );
    quiet(
        "set -u\nother=(ok)\nitems=(ok)\nf() {\n  case \"$key\" in\n    other) : ;;&\n    items) unset \"$key\" ;;\n  esac\n}\nf\nprintf '%s\\n' \"${other[@]}\"\n",
    );
}

#[test]
fn indexed_eq_case_subject_nocasematch_arith_assoc_and_test_fn() {
    quiet("set -u\nitems=()\ni=0\nitems[i==0]=ready\n: \"${items[@]}\"\n");
    let res = analyze(
        "set -u\nother=(a)\ntarget=other\ncase $target in\n  \"$((target=1))\") : ;;\n  other) unset \"$target\" ;;\nesac\necho \"${other[@]}\"\n",
    );
    assert!(res.findings.is_empty());
    assert_eq!(res.unanalyzable.len(), 1);
    let res = analyze(
        "set -u\nITEMS=(ready)\ntarget=ITEMS\nshopt -s nocasematch\ncase \"$target\" in\n  items)\n    shopt -u nocasematch\n    unset \"$target\"\n    : \"${ITEMS[@]}\"\n    ;;\nesac\n",
    );
    assert_eq!(res.findings, vec![("ITEMS", 9)]);
    let res = analyze("set -u\nitems=()\n(( items[0]=1 ))\n: \"${items[@]}\"\n");
    assert!(res.findings.is_empty());
    assert_eq!(res.unanalyzable.len(), 1);
    reports("set -u\ndeclare -A items\n: \"${items[@]}\"\n", "items", 3);
    let res = analyze(
        "set -u\nn=0\nslots=(ready)\nitems=()\nif [[ $n != 0 ]]; then items=(ready); else items=(); fi\n: \"${slots[n++]}\"\nif [[ $n != 0 ]]; then printf '%s\\n' \"${items[@]}\"; fi\n",
    );
    assert_eq!(res.unanalyzable.len(), 1);
    let res = analyze(
        "set -u\ntest() { return 0; }\nitems=()\nif test a; then items=(ready); fi\nif test a; then : \"${items[@]}\"; fi\n",
    );
    assert_eq!(res.unanalyzable.len(), 1);
}
