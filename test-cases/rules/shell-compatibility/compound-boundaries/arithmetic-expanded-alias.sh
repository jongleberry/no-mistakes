#!/bin/bash
set -u
items=()
declaration=()
dep=0
suffix=p
expr=de"$suffix"
declare other=de"$suffix"
((expr)) && items=(ok)
((other)) && declaration=(ok)
dep=1
((expr)) && printf '%s\n' "${items[@]}"
((other)) && printf '%s\n' "${declaration[@]}"
