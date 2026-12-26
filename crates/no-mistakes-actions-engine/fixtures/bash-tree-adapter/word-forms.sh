cat <(echo a) >(cat)
echo `printf '%s' \$a \`b\` \\c \d`
echo $'it\'s\\ok' $'${{ vars.A }}'
echo "${FOO:-bar}"
echo $((1 + 2)) "$((3 + 4))"
cat <<EOF > "$(echo out)"
$(echo body)
EOF
