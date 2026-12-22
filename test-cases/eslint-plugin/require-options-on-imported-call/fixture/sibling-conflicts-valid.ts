import { enqueue, submitWithReq } from "@fixture/jobs";

// Different whenValue
enqueue({ deduplication: { mode: "throttle", ttl: 1 } });

// Omitted forbidProperty
enqueue({ deduplication: { mode: "debounce" } });

// Definitely undefined forbidProperty
const undef = undefined;
enqueue({ deduplication: { mode: "debounce", ttl: undefined } });
enqueue({ deduplication: { mode: "debounce", ttl: void 0 } });
enqueue({ deduplication: { mode: "debounce", ttl: undef } });

// Later static override clears the conflict
enqueue({ deduplication: { mode: "debounce", ttl: 1, mode: "throttle" } });
enqueue({ deduplication: { mode: "debounce", ttl: 1, ttl: undefined } });

// Spread or dynamic computed key AFTER either property leaves it unproven
declare const extra: Record<string, unknown>;
declare const dynKey: string;
enqueue({ deduplication: { mode: "debounce", ttl: 1, ...extra } });
enqueue({ deduplication: { mode: "debounce", ttl: 1, [dynKey]: 0 } });

// Strict type matching (no coercion)
enqueue({ version: "2", legacyFlag: true });
enqueue({ sync: 1, callbackUrl: "https://example.com" });
enqueue({ parentId: undefined, inherited: true });
enqueue({ offset: 1, cursor: "abc" });

// Non-literal / mutable / unknown whenValue
let mutableMode = "debounce";
mutableMode = "throttle";
declare function getMode(): string;
export function dynamicValues(paramMode: string) {
  enqueue({ deduplication: { mode: mutableMode, ttl: 1 } });
  enqueue({ deduplication: { mode: paramMode, ttl: 1 } });
  enqueue({ deduplication: { mode: getMode(), ttl: 1 } });
}

// Non-object options arg, spread before optionsPosition, missing/non-object objectPath
enqueue("not-an-object");
enqueue(...[extra]);
enqueue({});
enqueue({ deduplication: "not-an-object" });
enqueue({ deduplication: null });
enqueue({ other: { mode: "debounce", ttl: 1 } });

// Unrelated callee & shadowed global
function localEnqueue(opts: unknown) {
  return opts;
}
localEnqueue({ deduplication: { mode: "debounce", ttl: 1 } });
function shadowed(dispatchGlobal: (opts: unknown) => void) {
  dispatchGlobal({ mode: "debounce", ttl: 1 });
}
void shadowed;

// Satisfies both requiredProperties and forbiddenSiblingOptions
submitWithReq({ name: "sync", deduplication: { mode: "throttle", ttl: 1 } });

// Suppressions
// no-mistakes-disable-next-line require-options-on-imported-call
enqueue({ deduplication: { mode: "debounce", ttl: 1 } });
// eslint-disable-next-line no-mistakes/require-options-on-imported-call
enqueue({ deduplication: { mode: "debounce", ttl: 1 } });
