import { expect } from "vitest";

declare const x: unknown;
declare const status: number | undefined;
declare const response: { status: number };
declare const error: unknown;
declare const result: {
  ok: boolean;
  error: unknown;
  user: { active: boolean } | null;
};

// Positive cases (nullish-disjunction)
expect(x === undefined || typeof x === "object").toBe(true);
expect(undefined === x || typeof x === "object").toEqual(true);
expect(x == null || (Array.isArray(x) && x.length > 0)).toStrictEqual(true);
expect(typeof x === "undefined" || Array.isArray(x)).toBeTruthy();
expect(null === result.user || result.user.active).toBe(true);
expect(result.error === void 0 || typeof result.error === "object").not.toBe(false);
expect("undefined" == typeof x || (typeof x === "number" && x > 0)).not.toBeFalsy();

const check = x === undefined || typeof x === "object";
expect(check).toBe(true);

// no-mistakes-disable-next-line test-no-nullish-tolerant-assertion -- optional field in legacy payload
expect(x === undefined || typeof x === "object").toBe(true);

// Near-misses (allowed)
expect(x === "a" || x === "b").toBe(true);
expect(x === undefined || x === null).toBe(true);
expect(x !== undefined && typeof x === "object").toBe(true);
expect(error === undefined || result.ok).toBe(true);
expect(x === undefined || typeof x === "object").toBe(false);
expect(x === undefined || typeof x === "object").not.toBe(true);
expect(x === undefined).toBe(true);
expect(status === undefined || response.status === 200).toBe(true);
expect(status === undefined || ({ status: 200, ok: false }).ok).toBe(true);
