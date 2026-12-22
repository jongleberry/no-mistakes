import { cases, fallback, prepare } from "./scenarios";

for (const { run } of cases) run();

let run;
run = fallback;
run();

for (const run in cases) cases[run].run();

function execute(run) {
  run();
}

try {
  prepare();
} catch (run) {
  if (typeof run === "function") run();
}

function retry({ run = fallback } = {}) {
  run();
}

execute(fallback);
retry();
