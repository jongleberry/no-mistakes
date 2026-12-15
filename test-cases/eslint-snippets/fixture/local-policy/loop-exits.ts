import { loom } from "weaving";
const local = () => 0;

let stopped = local;
for (const item of [1, 2]) {
  stopped();
  stopped = loom;
  (() => { throw item; })();
}

let initializer = local;
for (const item of [1, 2]) {
  initializer();
  initializer = loom;
  const value = (function () { log(item); throw item; })();
}

let conditional = local;
for (const item of [1, 2]) {
  conditional();
  conditional = loom;
  (() => { if (item === 2) throw item; })();
}

let returns = local;
for (const item of [1, 2]) {
  returns();
  returns = loom;
  (() => { if (item === 1) return; throw item; })();
}

let rejected = local;
for (const item of [1, 2]) {
  rejected();
  rejected = loom;
  (async () => { throw item; })();
}

let lazy = local;
for (const item of [1, 2]) {
  lazy();
  lazy = loom;
  (function* () { throw item; })();
}

let unknown = local;
for (const item of [1, 2]) {
  unknown();
  unknown = loom;
  processItem(item);
}

let normal = local;
for (const item of [1, 2]) {
  normal();
  normal = loom;
  (() => item)();
}
