import { loom as spin } from "weaving";
const disabled = false;
const enabled = true;
let disabledAnd = { run: local };
for (const item of [1, 2]) {
  const reset = (() => { try { return () => { disabledAnd = {}; }; } finally {
    disabledAnd.run ||= local;
    disabledAnd.run();
    disabledAnd ??= {};
    disabledAnd.run = disabled && spin;
  } })();
}
let disabledChoice = { run: local };
for (const item of [1, 2]) {
  const reset = (() => { try { return () => { disabledChoice = {}; }; } finally {
    disabledChoice.run ??= local;
    disabledChoice.run();
    disabledChoice ??= {};
    disabledChoice.run = disabled ? spin : null;
  } })();
}
let enabledAnd = { run: local };
for (const item of [1, 2]) {
  const reset = (() => { try { return () => { enabledAnd = {}; }; } finally {
    enabledAnd.run ||= local;
    enabledAnd.run();
    enabledAnd ??= {};
    enabledAnd.run = enabled && spin;
  } })();
}
let enabledChoice = { run: local };
for (const item of [1, 2]) {
  const reset = (() => { try { return () => { enabledChoice = {}; }; } finally {
    enabledChoice.run ??= local;
    enabledChoice.run();
    enabledChoice ??= {};
    enabledChoice.run = enabled ? spin : null;
  } })();
}
let unknownAnd = { run: local };
for (const item of [1, 2]) {
  const reset = (() => { try { return () => { unknownAnd = {}; }; } finally {
    unknownAnd.run ||= local;
    unknownAnd.run();
    unknownAnd ??= {};
    unknownAnd.run = unknown && spin;
  } })();
}
let unknownChoice = { run: local };
for (const item of [1, 2]) {
  const reset = (() => { try { return () => { unknownChoice = {}; }; } finally {
    unknownChoice.run ??= local;
    unknownChoice.run();
    unknownChoice ??= {};
    unknownChoice.run = unknown ? spin : null;
  } })();
}
function run(value = (enabled && spin)()) {
  const enabled = false;
}
run();
