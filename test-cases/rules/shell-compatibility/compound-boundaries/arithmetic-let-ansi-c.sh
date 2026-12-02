#!/bin/bash
set -u
items=()
expr='items[0]=1'
let $'\x65xpr'
printf '%s\n' "${items[@]}"
leading=()
leading_expr=$'\0''leading[0]=1'
((leading_expr))
printf '%s\n' "${leading[@]}"
middle=()
middle_expr='mid'$'\0ignored''dle[0]=1'
((middle_expr))
printf '%s\n' "${middle[@]}"
trailing=()
trailing_expr=$'trailing[0]=1\0ignored'
((trailing_expr))
printf '%s\n' "${trailing[@]}"
