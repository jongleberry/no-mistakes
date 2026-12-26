enter() { cd scripts; }
local_only() ( cd scripts )
local_only
./scripts/before.sh
enter
./check.sh
# case
enter() { "cd" scripts; }
./scripts/before.sh
enter
./check.sh
# case
enter() { command cd scripts; }
./scripts/before.sh
enter
./check.sh
# case
wrapper() { enter; }
enter() { cd scripts; }
./scripts/before.sh
wrapper
./check.sh
# case
echo "$(enter; ./scripts/before.sh)"
enter() { cd scripts; }
echo "$(enter; ./check.sh)"
# case
enter() { cd scripts; }
./scripts/before.sh
cat <(enter; ./check.sh)
# case
enter() { cd scripts; }
bash -c 'enter; ./scripts/before.sh'
echo "$(wrapper() { enter; }; wrapper; ./check.sh)"
# case
enter() { cd scripts; }
echo "$(enter; ./check.sh)"
./scripts/before.sh
cat >(enter; ./check.sh)
# case
show_stack() { dirs; }
show_stack
./scripts/before.sh
pushd scripts
clear_stack() { dirs -c; }
clear_stack
popd || true
./scripts/check.sh
