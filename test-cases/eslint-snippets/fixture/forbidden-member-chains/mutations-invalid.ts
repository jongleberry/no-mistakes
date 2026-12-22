// Direct assignment on banned object and leaf property
process.env.MODE = "test";
process.env = {};
process.env["MODE"] = "test";
declare const envKey: string;
process.env[envKey] = "test";

// Compound and logical assignments
process.env.COUNT += "1";
process.env.MODE ??= "dev";
process.env.MODE ||= "dev";
process.env.MODE &&= "prod";

// Update expressions (prefix and postfix ++ / --)
process.env.COUNT++;
++process.env.COUNT;
process.env.COUNT--;
--process.env.COUNT;

// delete
delete process.env.MODE;
delete process.env[envKey];

// Destructuring assignment targets (object, array, rest, default, nested)
declare const src: any;
({ a: process.env.MODE } = src);
({ a: process.env.MODE = "fallback" } = src);
({ ...process.env } = src);
[process.env.MODE] = src;
[...process.env] = src;
[{ a: process.env.MODE }] = src;

// for..in and for..of write targets
for (process.env.MODE of ["a", "b"]) {
  void 0;
}
for (process.env.MODE in src) {
  void 0;
}
for ({ a: process.env.MODE } of [src]) {
  void 0;
}

// Object.assign forms
Object.assign(process.env, { MODE: "test" });
Object.assign(process.env, src);
Object["assign"](process.env, { MODE: "test" });
Object[`assign`](process.env, { MODE: "test" });
const assignKey = "assign";
Object[assignKey](process.env, { MODE: "test" });
Object?.assign(process.env, { MODE: "test" });
Object.assign?.(process.env, { MODE: "test" });
globalThis.Object.assign(process.env, { MODE: "test" });
(0, Object.assign)(process.env, { MODE: "test" });
Object.assign.call(null, process.env, { MODE: "test" });
Object.assign.apply(null, [process.env, { MODE: "test" }]);
const assignAlias = Object.assign;
const { assign: destructuredAssign } = Object;
assignAlias(process.env, { MODE: "test" });
destructuredAssign(process.env, { MODE: "test" });

// Specific leaf rule (flags.debug) and wildcard rule (*.panel.open)
flags.debug = true;
flags[envKey] = true;
Object.assign(flags, { debug: true });
Object.assign(flags, { [envKey]: true });
other.panel.open = true;
other.panel.open.state = true;
other.panel[envKey] = true;

// Code after return and inside finally still checked
export function afterExit() {
  return;
  process.env.MODE = "test";
}

export function inFinally() {
  try {
    return 1;
  } finally {
    delete process.env.MODE;
  }
}

// Suppression works
// no-mistakes-disable-next-line forbidden-member-chains
process.env.MODE = "allowed-by-comment";

// TypeScript wrappers around mutation targets
(process.env as Record<string, string>).MODE = "test";
Object.assign(process.env as Record<string, string>, { MODE: "test" });

// Middle wildcard in mutation mode (PR #8514 compatibility)
declare const fake: any;
caches.users.delete = fake;
Object.assign(caches.users, { delete: fake });
