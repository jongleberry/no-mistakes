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
