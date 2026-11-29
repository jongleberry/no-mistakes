#!/bin/bash
set -u
items=()
expr=items
expr+='[0]=1'
later_expr=deferred
later_expr+='[0]=1'
change() { ((expr)); }
wrapper() { later; }
later() { ((later_expr)); }
change
printf '%s\n' "${items[@]}"
deferred=()
wrapper
printf '%s\n' "${deferred[@]}"
