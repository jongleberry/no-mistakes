#!/bin/bash
set -u
items=(ok)
(
    (only_sibling() { items=(); })
    (
        run() { only_sibling 2>/dev/null || :; }
        run
        printf '%s\n' "${items[@]}"
    )
)
