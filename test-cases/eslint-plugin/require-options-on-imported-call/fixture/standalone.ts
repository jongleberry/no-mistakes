const settings = { mode: "quiet", delay: 2 };
const other = { mode: flag ? "quiet" : "normal", ...(flag ? { delay } : {}) };
getStore().items.add({});
stores[i].items.add({});
(primary || backup).items.add({});
(flag ? primary : backup).items.add({});
const wrapped = { settings: { mode: "quiet", ...(flag && { delay }) } };

// Clean twins
getStore().items.add({ token: "ok" });
stores[i].items.add({ token: "ok" });
(primary || backup).items.add({ token: "ok" });
stores[i].other.add({});
stores[i][key].add({});
stores[i].items[key]({});
const outer = { delay, settings: { mode: "quiet" } };
const split = { ...(flag ? { mode: "quiet" } : { delay }) };
const overridden = { mode: "quiet", ...(flag ? { delay } : {}), delay: undefined };
const unknown = { mode: "quiet", delay, ...extra };
// no-mistakes-disable-next-line require-options-on-imported-call
const ignored = { mode: "quiet", delay };
const opposite = { mode: flag ? "quiet" : "normal", ...(flag ? {} : { delay }) };
const separate = { ...(flag ? { mode: "quiet" } : {}), ...(!flag && { delay }) };
const absent = { mode: flag ? "quiet" : "normal", delay: flag ? undefined : 2 };
const cleared = { mode: "quiet", delay, [key]: 1 };
const disabled = { mode: "quiet", ...(false && { delay }) };
const opaque = { mode: "quiet", ...(isReady() ? {} : { delay: undefined }) };
const member = { mode: opts.quiet ? "quiet" : "normal", ...(opts.quiet ? {} : { delay }) };
const comparison = { ...(kind === "a" && { mode: "quiet" }), ...(kind !== "a" && { delay }) };
const distinct = { ...(kind === "a" && { mode: "quiet" }), ...(kind === "b" && { delay }) };
const compound = { mode: flag && ready ? "quiet" : "normal", ...(!(flag && ready) && { delay }) };
// These guards agree, so both options can be present.
const matching = { mode: ready ? "quiet" : "normal", ...(!ready ? {} : { delay }) };
const sameKind = { ...(kind === "a" && { mode: "quiet" }), ...(kind !== "a" ? {} : { delay }) };

// Repeated expressions that can change state are independent evaluations.
const toggled = { mode: (toggle = !toggle) ? "quiet" : "normal", ...((toggle = !toggle) ? { delay } : {}) };
const called = { mode: next() ? "quiet" : "normal", ...(next() && { delay }) };
const updated = { mode: i++ === 0 ? "quiet" : "normal", ...(i++ === 0 && { delay }) };
let current = false;
const changing = {
  get quiet() {
    current = !current;
    return current;
  },
};
const getter = { mode: changing.quiet ? "quiet" : "normal", ...(changing.quiet && { delay }) };
function changedBetweenReads(local: boolean) {
  return { mode: local ? "quiet" : "normal", flip: local = !local, ...(local ? { delay } : {}) };
}
const globalChange = { mode: globalFlag ? "quiet" : "normal", flip: globalFlag = !globalFlag, ...(globalFlag && { delay }) };
const setterOnly = { mode: "quiet", ...{ set delay(value) {} } };
const paired = { mode: "quiet", ...{ get delay() { return 2; }, set delay(value) {} } };
const reverse = { mode: "quiet", ...{ set delay(value) {}, get delay() { return 2; } } };
const overwritten = { mode: "quiet", ...{ get delay() { return 2; }, delay: 1, set delay(value) {} } };
const pattern = /x/;
const zero = 0n;
const regexGuard = { mode: pattern ? "normal" : "quiet", delay: 2 };
const bigintGuard = { mode: "quiet", ...(zero && { delay }) };
const truthy = { mode: "quiet", ...([] ? {} : { delay }) };
const falsy = { mode: "quiet", ...(void 0 ? { delay } : {}) };
const fixed = { mode: "quiet", ...(1 === 2 && { delay }) };
const shortCircuit = { mode: flag && false ? "quiet" : "normal", delay };
const never = !pattern;
const negated = { mode: never ? "quiet" : "normal", delay };
const missing = { mode: undefined ? "quiet" : "normal", delay };
const fallback = { mode: (flag || true) ? "normal" : "quiet", delay };
const defaulted = { mode: (false ?? false) ? "quiet" : "normal", delay };
const typeGuard = { mode: typeof flag ? "normal" : "quiet", delay };
const numeric = { mode: -1 ? "normal" : "quiet", delay };
const enabled = true;
const repeated = { mode: enabled && enabled ? "normal" : "quiet", delay };
const shared = enabled && enabled;
const aliases = { mode: shared && shared ? "normal" : "quiet", delay };
const recursive = recursive && false;
const cycle = { mode: recursive ? "quiet" : "normal", delay };
const preserved = { mode: (enabled ?? false) ? "normal" : "quiet", delay };
const keepZero = { mode: (0 ?? true) ? "quiet" : "normal", delay };
const keepEmpty = { mode: ("" ?? true) ? "quiet" : "normal", delay };
const useDefault = { mode: (null ?? true) ? "normal" : "quiet", delay };
const useNestedDefault = { mode: ((flag && null) ?? false) ? "quiet" : "normal", delay };
const useUndefined = { mode: (undefined ?? true) ? "normal" : "quiet", delay };
const either = { mode: ((flag ? 0 : null) ?? false) ? "quiet" : "normal", delay };
const infinity = { mode: Infinity ? "normal" : "quiet", delay };
const notNumber = { mode: (NaN ?? true) ? "quiet" : "normal", delay };
function impossible(kind: string, on: boolean) {
  const both = kind === "a" && kind === "b";
  const direct = { mode: kind === "a" && kind === "b" ? "quiet" : "normal", delay };
  const indirect = { mode: both ? "quiet" : "normal", delay };
  const inverted = { mode: on && !on ? "quiet" : "normal", delay };
  const always = { mode: on || !on ? "normal" : "quiet", delay };
  return [direct, indirect, inverted, always];
}
function uninitialized() {
  let local;
  const noValue = { mode: local ? "quiet" : "normal", delay };
  const noSpread = { mode: "quiet", ...(local && { delay }) };
  const noComparison = { mode: local === "quiet" ? "quiet" : "normal", delay };
  function helper() {}
  const callable = { mode: helper ? "normal" : "quiet", delay };
  return [noValue, noSpread, noComparison, callable];
}

// No-op spreads preserve both siblings.
const nothing = { mode: "quiet", delay: 2, ...null };
const optionalTrace = { mode: "quiet", delay: 2, ...(opts.trace ? { trace: true } : undefined) };

// Getters execute while the object is being copied.
const removed = { mode: "quiet", ...{ get trace() { delete this.delay; return true; }, delay: 2 } };
const emptyGetter = { mode: "quiet", ...{ get delay() {} } };
function unsetOptions() {
  let delay;
  const alias = delay;
  const direct = { mode: "quiet", delay };
  const indirect = { mode: "quiet", delay: alias };
  const fallback = { mode: "quiet", delay: delay ?? undefined };
  return [direct, indirect, fallback];
}
const explicitNull = { mode: "quiet", delay: null };
