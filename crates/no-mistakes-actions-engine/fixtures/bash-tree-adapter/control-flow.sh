echo hi | cargo insta accept
helper() { echo ok; }
for x in a b; do echo "$x"; done
select x in a b; do echo "$x"; done
for ((i=$(echo 0); i<2; i++)); do echo "$i"; done
{ echo hi; } > "$(echo out)"
{ cat; } <<EOF
$(echo body)
EOF
! false
X=1 echo hi > "$(echo out)"
(( $(echo 1) ))
while read -r line; do echo "$line"; done < <(echo a)
