#!/usr/bin/env bash
set -euo pipefail

dyn="OTHER"
cond=false

(
  dynamic_elem=(A "$dyn")
  unset "${dynamic_elem[@]}"
  echo "${dynamic_elem[@]}"
)

(
  reassigned=(A B)
  reassigned=("$dyn")
  unset "${reassigned[@]}"
  echo "${reassigned[@]}"
)

(
  cond_reassign=(A B)
  if [[ "$cond" == true ]]; then
    cond_reassign=("$dyn")
  fi
  unset "${cond_reassign[@]}"
  echo "${cond_reassign[@]}"
)

(
  rev_cond=("$dyn")
  if [[ "$cond" == true ]]; then
    rev_cond=(A B)
  fi
  unset "${rev_cond[@]}"
  echo "${rev_cond[@]}"
)

(
  unquoted=(A B)
  unset ${unquoted[@]}
  echo "${unquoted[@]}"
)

(
  starred=(A B)
  unset "${starred[*]}"
  echo "${starred[@]}"
)

(
  sliced=(A B)
  unset "${sliced[@]:1}"
  echo "${sliced[@]}"
)

(
  flag_elem=(-f A)
  unset "${flag_elem[@]}"
  echo "${flag_elem[@]}"
)

(
  arith_elem=('other[i+1]')
  unset "${arith_elem[@]}"
  echo "${arith_elem[@]}"
)

(
  case_lower_fn() {
    local -l lowered=(FOO)
    unset "${lowered[@]}"
    echo "${lowered[@]}"
  }
  case_lower_fn
)

(
  my_exit() { exit 1; }
  fn_names=(my_exit)
  unset "${fn_names[@]}"
  after_unset=()
  my_exit
  echo "${after_unset[@]}"
)
