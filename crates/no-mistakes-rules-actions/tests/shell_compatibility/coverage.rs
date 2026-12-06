use super::analyze;

#[test]
fn global_array_declaration_starts_empty_inside_a_function() {
    let result = analyze(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/shell-compatibility/bash-region-coverage/declare-global-array.sh"
    )));
    assert_eq!(result.findings, vec![("global_items", 6)]);
    assert!(result.unanalyzable.is_empty());
}

#[test]
fn subshell_return_does_not_short_circuit_array_initialization_in_the_function() {
    let result = analyze(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/shell-compatibility/bash-region-coverage/return-in-subshell.sh"
    )));
    assert!(result.findings.is_empty());
    assert!(result.unanalyzable.is_empty());
}

#[test]
fn unclosed_array_assignment_is_not_a_nounset_expansion() {
    let result = analyze("items=(\n");
    assert!(result.findings.is_empty());
    assert!(result.unanalyzable.is_empty());
}

#[test]
fn review_round_2_branch_coverage() {
    let result = analyze(
        r#"#!/bin/bash
set -u
function fn_if if [[ ${#items[@]} -eq 0 ]]; then exit 1; fi
function fn_arith (( idx++ ))
function fn_extra a b
unset
unset "$dyn"
unset -f -- 'bad-name' "$dyn"
unset foo -- bar
f() { ( unset -f a ); }
cleanup() { unset -f a; unset -f b; }
stop_here() { exit 1; }
drop_stop() { unset -f stop_here; }
if maybe; then drop_stop; fi
items=()
[[ ${#items[@]} -eq 0 ]] && stop_here
printf '%s\n' "${items[@]}"
if [[ ${#items[@]} -eq 0 ]]; then items=(ok); else printf '%s\n' "${items[@]}"; fi
case x in
  a) items=() ;;&
  "${items[@]}") : ;;
esac
printf '%s\n' '$((unclosed' 'unclosed
printf '%s\n' $((1+2
"#,
    );
    assert!(result.findings.iter().any(|(name, _)| *name == "items"));
    assert!(!result.unanalyzable.is_empty());
}

#[test]
fn conditional_and_dynamic_fn_unset_and_substring_condition_deps() {
    let skipped = analyze(
        r#"#!/bin/bash
set +u
enable() { set -u; }
false && unset -f enable
enable
items=()
printf '%s\n' "${items[@]}"
"#,
    );
    assert_eq!(skipped.findings, vec![("items", 7)]);

    let cond_in_fn = analyze(
        r#"#!/bin/bash
set +u
enable() { set -u; }
cleanup() { false && unset -f enable; }
cleanup
enable
items=()
printf '%s\n' "${items[@]}"
"#,
    );
    assert_eq!(cond_in_fn.findings, vec![("items", 8)]);

    let dyn_unset = analyze(
        r#"#!/bin/bash
set -u
stop_here() { exit 1; }
drop_dyn() { unset -f "$name"; }
name=stop_here
drop_dyn
a=()
[[ ${#a[@]} -eq 0 ]] && stop_here
printf '%s\n' "${a[@]}"
"#,
    );
    assert_eq!(dyn_unset.findings, vec![("a", 9)]);

    let substr = analyze(
        r#"#!/bin/bash
set -u
text=ab; offset=0; items=()
[[ ${text:offset:1} == a ]] && items=(x)
offset=1
[[ ${text:offset:1} == a ]] && printf '%s\n' "${items[@]}"
[[ ${text:${idx}:1} == a ]] && printf '%s\n' "${items[@]}"
[[ ${text:offset == a ]] && printf '%s\n' "${items[@]}"
"#,
    );
    assert!(substr.findings.is_empty());
    assert!(substr.unanalyzable.iter().any(|(line, _)| *line == 6));

    let case_chains = analyze(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/shell-compatibility/bash-arithmetic/case-chains.sh"
    )));
    assert_eq!(case_chains.findings, [("alpha", 11)]);

    let empty_to_maybe = analyze(
        r#"#!/bin/bash
set -u
gate=(); items=()
for x in a b; do
  if [[ ${#gate[@]} -gt 0 ]]; then printf '%s\n' "${items[@]}"; fi
  gate=(ready)
done
"#,
    );
    assert_eq!(empty_to_maybe.findings, vec![("items", 5)]);

    let brace_pattern = analyze(
        r#"#!/bin/bash
set -u
items=()
value=$(case x in {) :;; esac)
{ items=(ok); } \
  2>/dev/null/out
{ :; } 2
unset 1bad -- a
f() { ( return ); }
for x in a; do ( break ); break 0; done
break
printf '%s\n' "${items[@]}"
"#,
    );
    assert!(brace_pattern.findings.iter().any(|(n, _)| *n == "items"));
}

#[test]
fn inline_arith_write_in_condition_and_unterminated_ansi_c_array_literal() {
    let cond = analyze(
        r#"#!/bin/bash
set -u
x=0
items=()
[[ $((x++)) -eq 0 ]] && items=(ok)
x=1
[[ $((x++)) -eq 0 ]] && printf '%s\n' "${items[@]}"
y=()
[[ "${x:=1}" == 1 ]] && y=(ok)
[[ "${x:=1}" == 1 ]] && printf '%s\n' "${y[@]}"
"#,
    );
    assert!(cond.findings.is_empty());
    assert!(cond.unanalyzable.iter().any(|(line, _)| *line == 7));

    let unterminated = analyze("items=(\n  $'unterminated\n");
    assert!(unterminated.findings.is_empty());
}
