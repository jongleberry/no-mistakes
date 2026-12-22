// Reads stay allowed in mutation mode
const mode = process.env.MODE;
const { MODE } = process.env;
const fromFn = process.env.MODE?.trim();
const otherRead = flags.debug;
const panelRead = other.panel.open;
void [mode, MODE, fromFn, otherRead, panelRead];

// Object.assign reading FROM banned object into a fresh target is allowed
const copy = Object.assign({}, process.env);
void copy;

// 1-arg Object.assign mutates nothing
Object.assign(process.env);

// Spread target in Object.assign is unknown
declare const assignArgs: [Record<string, string>, Record<string, string>];
Object.assign(...assignArgs);

// Non-literal .apply args are unknown
Object.assign.apply(null, assignArgs);

// Mutating a different leaf property on flags stays quiet
flags.other = true;
Object.assign(flags, { other: true });

// Wildcard with zero matching path segments stays quiet (#8513)
declare const k1: string;
declare const k2: string;
other[k1][k2] = true;

// Computed key and default value in destructuring assignment are reads, not writes
declare const src: any;
let out: any;
({ [process.env.MODE]: out } = src);
({ a: out = process.env.MODE } = src);
void out;

// for..in / for..of RHS is a read, not a write
for (const key of Object.keys(process.env)) {
  void key;
}
for (const key in process.env) {
  void key;
}

// Mutating a property on a deeper nested object does not mutate process.env itself.
process.env.NESTED.x = "1";

// Unary read operators (not delete)
void process.env.MODE;
typeof process.env.MODE;
!process.env.MODE;

// Shadowed Object does not trigger Object.assign check
export function shadowedObject(Object: { assign: (...args: unknown[]) => unknown }) {
  Object.assign(process.env, { MODE: "test" });
}

// Middle wildcard read stays allowed in mutation mode
caches.users.delete("id");
