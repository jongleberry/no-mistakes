cat <(bash scripts/input.sh) > >(bash scripts/output.sh)
echo '<(bash scripts/literal.sh)'
(cd scripts && ./inside.sh)
./scripts/outside.sh
if test -n "$CI"; then cd scripts; fi
./scripts/conditional.sh
