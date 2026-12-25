#!/usr/bin/env bash
# Static analyzer input only; never execute this fixture. Quote removal shortens
# the text before each write, and emoji and accents are several bytes long.
docker run --rm builder bash -c "
echo \"\$HOST \$USER ✅\"
git config --global user.name bot
"
ssh deploy@example.com <<EOF
cd \$HOME/app
git config --global user.email bot@example.com
EOF
bash -c '
git config user.name é'
eval "echo \"é ✅\"
git config user.name bot"
su --command="echo \"ü\"
git config user.name bot" builder
printf "\"é\"\ngit config user.name bot\n" | sh
bash <<<"echo \"é\"
git config user.name bot"
bash <<EOF
echo "✅ \$HOME \$USER \$PATH"
git config user.name bot
EOF
ssh builder@example.com "echo \"café\" &&
git config user.name bot"
