import { enqueue } from "@fixture/jobs";

const DEBOUNCE = "debounce";
const NEG = -1;
const base = { extra: true };

// 1-level nested objectPath (string)
enqueue({ deduplication: { mode: "debounce", ttl: 1 } });

// 2-level nested objectPath (array)
enqueue({ job: { deduplication: { mode: "debounce", ttl: 1 } } });

// Top-level sibling conflict
enqueue({ mode: "debounce", ttl: 5 });

// const literal whenValue + template literal + TS wrappers + parens
enqueue({ deduplication: { mode: DEBOUNCE, ttl: 1 } });
enqueue({ deduplication: { mode: `debounce`, ttl: 1 } });
enqueue({ deduplication: { mode: "debounce" as const, ttl: 1 satisfies number } });
enqueue({ deduplication: { mode: ("debounce"), ttl: (1) } });

// Static computed keys
enqueue({ deduplication: { ["mode"]: "debounce", [`ttl`]: 1 } });

// Spread and dynamic key BEFORE both properties still prove the conflict
declare const dynKey: string;
enqueue({ deduplication: { ...base, mode: "debounce", ttl: 1 } });
enqueue({ deduplication: { [dynKey]: 0, mode: "debounce", ttl: 1 } });

// Numeric, negative numeric, boolean, and null whenValue
enqueue({ version: 2, legacyFlag: true });
enqueue({ offset: NEG, cursor: "abc" });
enqueue({ sync: true, callbackUrl: "https://example.com" });
enqueue({ parentId: null, inherited: true });

// Later static override that activates the conflict
enqueue({ deduplication: { mode: "throttle", ttl: 1, mode: "debounce" } });

// Accessor property counts as forbidden sibling present
enqueue({ deduplication: { mode: "debounce", get ttl() { return 1; } } });

// Optional chaining, .call, .apply
enqueue?.({ deduplication: { mode: "debounce", ttl: 1 } });
enqueue.call(null, { deduplication: { mode: "debounce", ttl: 1 } });
enqueue.apply(null, [{ deduplication: { mode: "debounce", ttl: 1 } }]);

// Shorthand whenProperty referencing const
const mode = "debounce";
enqueue({ deduplication: { mode, ttl: 1 } });

// Code after return, hoisted function, and finally still checked
export function afterExit() {
  return;
  enqueue({ deduplication: { mode: "debounce", ttl: 1 } });
}

export function withFinally() {
  try {
    return 1;
  } finally {
    enqueue({ deduplication: { mode: "debounce", ttl: 1 } });
  }
}

// Global target & receiver target
dispatchGlobal({ mode: "debounce", ttl: 1 });
client.jobs.create({ mode: "debounce", ttl: 1 });

// Custom per-conflict message
enqueue({ mode: "debounce", priority: 2 });

// Combined requiredProperties + forbiddenSiblingOptions reports both
submitWithReq({ deduplication: { mode: "debounce", ttl: 1 } });
import { submitWithReq } from "@fixture/jobs";
