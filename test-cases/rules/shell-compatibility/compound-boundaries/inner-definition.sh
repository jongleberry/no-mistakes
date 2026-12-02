#!/bin/bash
set -u
items=(seed)
outer() {
    inner() { items=(); }
}
inner
printf '%s\n' "${items[@]}"
clear_top_level() { items=(); }
clear_top_level
printf '%s\n' "${items[@]}"
