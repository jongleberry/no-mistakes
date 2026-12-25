while read -r l; do echo "$l"; done <<< "$(cargo insta accept)"
until false; do break; done <<< "$(cargo insta accept)"
if true; then cat; fi <<< "$(cargo insta accept)"
f() { :; } > "$(cargo insta accept)"
echo hi > "$(echo out)"
echo hi <<< "$(echo in)"
cat <<EOF
$(echo body)
EOF
