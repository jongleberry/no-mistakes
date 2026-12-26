cat <(bash scripts/input.sh) > >(bash scripts/output.sh)
echo '<(bash scripts/literal.sh)'
(cd scripts && ./inside.sh)
./scripts/outside.sh
{ cd scripts; } >/dev/null | cat
./scripts/after-redirect.sh
< /dev/null | { cd scripts; }
./scripts/after-input.sh
((1)) | { cd scripts; }
./scripts/after-arithmetic.sh
true | ((1))
{ cd scripts; ./inside-braces.sh; cd ..; }
{ cd scripts; } <<EOF | cat
EOF
./scripts/after-heredoc.sh
f() { cd scripts; } | cat
./scripts/after-piped-definition.sh
g() { cd scripts; }
./scripts/after-definition.sh
bash "scripts/check\"name.sh"
for x in a; do { cd scripts; }; ./scripts/check.sh; done | cat
if test -n "$CI"; then cd scripts; fi
./scripts/conditional.sh
