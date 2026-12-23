# `except` names these launchers, never what they start.
sudo apt-get update
sudo -v
xargs timeout 5 rm < list.txt
xargs rm < list.txt
bash ./build.sh
bash -c 'tar -xf a.tar'
git --git-dir=.git status
git -C app status
bash -eo pipefail -c 'curl x'
bash --noprofile --norc -c 'curl x'
bash -s <<'EOF'
curl x
EOF
curl x | bash
